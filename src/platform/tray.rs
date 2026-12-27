//! Ocultación/restauración segura de la barra de tareas de Windows (y su bandeja).
//!
//! En Windows 11 la bandeja (red, volumen, reloj/fecha, iconos, chevron) es
//! contenido XAML de `Shell_TrayWnd`: ocultar sólo `TrayNotifyWnd` no la quita, y
//! recortar la región de la barra deja la barra cortada a la mitad (fondo cortado,
//! widgets de terceros junto a la bandeja y el escritorio al descubierto). Para el
//! modo «Solo traypop» se oculta la barra de tareas completa (`Shell_TrayWnd` y
//! `Shell_SecondaryTrayWnd`) con `ShowWindow(SW_HIDE)`: no queda ningún resto de la
//! barra ni de la bandeja y el escritorio ocupa toda la pantalla. Al salir o volver
//! a «traypop + barra de tareas» se muestra de nuevo.
//!
//! Reglas de diseño:
//! - Sólo se tocan ventanas de clase exacta `Shell_TrayWnd` / `Shell_SecondaryTrayWnd`.
//! - Mientras están ocultas se marcan con la propiedad de ventana
//!   `traypop.taskbar_hidden` (persiste aunque el proceso muera) para que el arranque
//!   siguiente pueda restaurarlas si hicieron falta (kill forzado).
//! - Los HWND ocultados se registran en un estado global para que el hook de panic,
//!   el manejador de Ctrl+C y `Drop` restauren la barra aunque el event loop no salga.
//! - La restauración es idempotente y verifica la clase antes de llamar a `ShowWindow`,
//!   evitando tocar un HWND reciclado por otro proceso.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetPropW, IsWindow, IsWindowVisible, PostMessageW, RemovePropW,
    SW_HIDE, SW_SHOW, SetPropW, ShowWindow, WM_CLOSE,
};
use windows::core::{BOOL, PCWSTR};

const TASK_BAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
/// Propiedad de ventana que marca una barra de tareas oculta por traypop.
const HIDDEN_PROP: &str = "traypop.taskbar_hidden";

struct Registry {
    app_hwnd: AtomicIsize,
    /// `true` mientras la ocultación esté pedida (aunque no se encontrara la barra aún).
    active: AtomicBool,
    /// HWND de barras de tareas ocultadas por nosotros, pendientes de restaurar.
    hidden: Mutex<Vec<isize>>,
    handler_installed: AtomicBool,
}

fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| Registry {
        app_hwnd: AtomicIsize::new(0),
        active: AtomicBool::new(false),
        hidden: Mutex::new(Vec::new()),
        handler_installed: AtomicBool::new(false),
    })
}

fn hidden_list() -> std::sync::MutexGuard<'static, Vec<isize>> {
    match registry().hidden.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Asocia el HWND de la app para que el manejador de Ctrl+C pueda pedirle un cierre limpio.
pub fn set_app_window(hwnd: HWND) {
    registry().app_hwnd.store(hwnd.0 as isize, Ordering::SeqCst);
}

pub fn clear_app_window() {
    registry().app_hwnd.store(0, Ordering::SeqCst);
}

/// Instala el hook de panic una sola vez. Restaura la barra antes de delegar en el hook previo.
pub fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore_tray();
            previous(info);
        }));
    });
}

/// Registra el manejador de Ctrl+C / cierre de consola. En builds GUI sin consola es inocuo.
pub fn install_console_handler() {
    if registry().handler_installed.swap(true, Ordering::SeqCst) {
        return;
    }
    // Si el proceso padre heredó CTRL+C como "ignorado" (p. ej. lanzado desde un
    // servicio o un lanzador con CREATE_NEW_PROCESS_GROUP), lo reactivamos.
    // SAFETY: HandlerRoutine = NULL y FALSE restauran el procesamiento normal.
    let _ = unsafe { SetConsoleCtrlHandler(None, false) };
    // SAFETY: función extern "system" válida, viva durante toda la ejecución.
    if unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), true) }.is_err() {
        registry().handler_installed.store(false, Ordering::SeqCst);
    }
}

pub fn uninstall_console_handler() {
    if registry().handler_installed.swap(false, Ordering::SeqCst) {
        // SAFETY: se desregistra exactamente la misma función registrada antes.
        let _ = unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), false) };
    }
}

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    match ctrl_type {
        CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT
        | CTRL_SHUTDOWN_EVENT => {
            // Síncrono y seguro desde este hilo: deja la barra visible de inmediato.
            restore_tray();

            // Pide al event loop de winit/eframe un cierre ordenado. Si la ventana ya no
            // existe, el proceso está saliendo de todos modos.
            let raw = registry().app_hwnd.load(Ordering::SeqCst);
            if raw != 0 {
                let hwnd = HWND(raw as *mut c_void);
                // SAFETY: PostMessageW es seguro entre hilos; no libera ni desreferencia nada.
                let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            BOOL(1)
        }
        _ => BOOL(0),
    }
}

/// Activa la ocultación y oculta las barras de tareas presentes. Devuelve cuántas
/// quedaron ocultas. Si no hay ninguna (p. ej. Explorer reiniciándose) la petición
/// queda activa para que `ensure_hidden` lo reintente.
pub fn hide_tray() -> usize {
    registry().active.store(true, Ordering::SeqCst);
    apply_hidden()
}

/// Reaplica la ocultación mientras siga activa: cubre un reinicio de Explorer, una
/// barra nueva (monitor secundario) o que Explorer haya vuelto a mostrar la barra.
/// No hace nada si la ocultación no está activa.
pub fn ensure_hidden() -> usize {
    if !registry().active.load(Ordering::SeqCst) {
        return 0;
    }
    apply_hidden()
}

/// Restaura barras de tareas que quedaron ocultas por una ejecución anterior
/// terminada a la fuerza (kill). Sólo toca barras ocultas con nuestra marca.
pub fn clear_stale_hide() -> usize {
    let mut restored = 0;
    for hwnd in collect_taskbars() {
        if !is_marked_hidden(hwnd) {
            continue;
        }
        unmark_hidden(hwnd);
        // SAFETY: la marca indica que la ocultó traypop; se deja visible otra vez.
        let hidden = unsafe { !IsWindowVisible(hwnd).as_bool() };
        if hidden {
            // SAFETY: `hwnd` es una barra de tareas viva de Explorer.
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            restored += 1;
        }
    }
    restored
}

/// Restaura todas las barras ocultadas. Idempotente y seguro de llamar desde Drop,
/// panic hook, manejador de consola o tras volver de `run_native`.
pub fn restore_tray() {
    registry().active.store(false, Ordering::SeqCst);
    let handles: Vec<isize> = {
        let mut hidden = hidden_list();
        hidden.drain(..).collect()
    };

    for raw in handles {
        restore_one(raw);
    }
    // Cinturón y tirantes: si alguna barra quedó marcada sin estar en la lista
    // (p. ej. un fallo a mitad de `apply_hidden`), también se restaura.
    for hwnd in collect_taskbars() {
        if is_marked_hidden(hwnd) {
            unmark_hidden(hwnd);
            // SAFETY: la marca es nuestra; se asegura de que quede visible.
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
            }
        }
    }
}

fn restore_one(raw: isize) {
    if raw == 0 {
        return;
    }
    let hwnd = HWND(raw as *mut c_void);
    // SAFETY: comprobamos que el HWND siga siendo una ventana viva de la clase
    // esperada antes de tocarla; nunca tocamos ventanas ajenas recicladas.
    unsafe {
        if IsWindow(Some(hwnd)).as_bool() && is_taskbar(hwnd) {
            unmark_hidden(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
}

/// Controlador RAII para la app: conoce el estado deseado y restaura al destruirse.
#[derive(Debug, Default)]
pub struct TrayController {
    hidden: bool,
}

impl TrayController {
    /// Aplica `hide`. Devuelve `Err` si se pidió ocultar y no se encontró la barra
    /// (la petición queda activa para reintentarla con `ensure`).
    pub fn set_hidden(&mut self, hide: bool) -> Result<(), String> {
        if hide {
            if self.hidden {
                return Ok(());
            }
            let count = hide_tray();
            self.hidden = true;
            if count == 0 {
                Err(
                    "no se encontró la barra de tareas (Shell_TrayWnd / Shell_SecondaryTrayWnd)"
                        .to_owned(),
                )
            } else {
                Ok(())
            }
        } else {
            self.restore();
            Ok(())
        }
    }

    /// Reintenta/aplica la ocultación si sigue activa (llamar periódicamente mientras `hidden`).
    pub fn ensure(&mut self) {
        if self.hidden {
            let _ = ensure_hidden();
        }
    }

    pub fn restore(&mut self) {
        restore_tray();
        self.hidden = false;
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.restore();
    }
}

// ---------------------------------------------------------------------------
// Win32: enumeración de barras de tareas y marca de ocultación
// ---------------------------------------------------------------------------

fn apply_hidden() -> usize {
    let mut hidden = hidden_list();
    for hwnd in collect_taskbars() {
        let raw = hwnd.0 as isize;
        // SAFETY: `hwnd` es una barra de tareas viva de Explorer.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        mark_hidden(hwnd);
        if !hidden.contains(&raw) {
            hidden.push(raw);
        }
    }
    // Quitar de la lista HWND que ya no existen (p. ej. Explorer se reinició).
    hidden.retain(|raw| {
        let hwnd = HWND(*raw as *mut c_void);
        // SAFETY: comprobación de ventana viva y clase antes de conservarla.
        unsafe { IsWindow(Some(hwnd)).as_bool() && is_taskbar(hwnd) }
    });
    hidden.len()
}

fn collect_taskbars() -> Vec<HWND> {
    let mut items: Vec<HWND> = Vec::new();
    // SAFETY: EnumWindows invoca el callback de forma síncrona con un puntero válido a `items`.
    let _ = unsafe {
        EnumWindows(
            Some(enum_taskbar),
            LPARAM((&mut items as *mut Vec<HWND>) as isize),
        )
    };
    items
}

unsafe extern "system" fn enum_taskbar(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` es el `&mut Vec<HWND>` pasado por `collect_taskbars`.
    let items = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    // SAFETY: `hwnd` lo proporciona EnumWindows y sigue siendo válido durante el callback.
    if is_taskbar(hwnd) {
        items.push(hwnd);
    }
    BOOL(1) // seguir enumerando
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_taskbar_class(class: &str) -> bool {
    TASK_BAR_CLASSES.contains(&class)
}

fn mark_hidden(hwnd: HWND) {
    let name = wide(HIDDEN_PROP);
    // SAFETY: `name` termina en NUL y vive durante la llamada. El puntero centinela
    // no nulo (dangling de alineación 1) solo indica "marcado".
    let _ = unsafe {
        SetPropW(
            hwnd,
            PCWSTR(name.as_ptr()),
            Some(HANDLE(std::ptr::dangling_mut::<c_void>())),
        )
    };
}

fn is_marked_hidden(hwnd: HWND) -> bool {
    let name = wide(HIDDEN_PROP);
    // SAFETY: `name` termina en NUL; GetPropW devuelve null si la propiedad no existe.
    let value = unsafe { GetPropW(hwnd, PCWSTR(name.as_ptr())) };
    !value.0.is_null()
}

fn unmark_hidden(hwnd: HWND) {
    let name = wide(HIDDEN_PROP);
    // SAFETY: `name` termina en NUL; si la propiedad no existe RemovePropW falla sin efectos.
    let _ = unsafe { RemovePropW(hwnd, PCWSTR(name.as_ptr())) };
}

fn is_taskbar(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    // SAFETY: `hwnd` proviene de una enumeración o de la lista de HWND vivos.
    is_taskbar_class(&unsafe { window_class(hwnd) })
}

/// SAFETY: `hwnd` debe ser una ventana viva o el llamador acepta que la consulta falle.
/// GetClassNameW no desreferencia memoria de usuario.
unsafe fn window_class(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    // SAFETY: el buffer y su longitud son correctos; GetClassNameW escribe como máximo ese tamaño.
    let length = unsafe { GetClassNameW(hwnd, &mut buffer) };
    if length <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buffer[..length as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_without_hidden_windows_is_noop() {
        restore_tray();
        restore_tray();
    }

    #[test]
    fn controller_toggle_off_is_idempotent() {
        let mut controller = TrayController::default();
        assert!(controller.set_hidden(false).is_ok());
        controller.restore();
    }

    #[test]
    fn taskbar_classes_are_matched_exactly() {
        assert!(is_taskbar_class("Shell_TrayWnd"));
        assert!(is_taskbar_class("Shell_SecondaryTrayWnd"));
        assert!(!is_taskbar_class("TrayNotifyWnd"));
        assert!(!is_taskbar_class("Shell_TrayWnd2"));
        assert!(!is_taskbar_class("shell_traywnd"));
        assert!(!is_taskbar_class(""));
    }
}
