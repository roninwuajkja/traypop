//! Ocultación/restauración segura de `TrayNotifyWnd` (reloj e iconos nativos).
//!
//! Reglas de diseño:
//! - Solo se ocultan ventanas visibles cuya clase sea exactamente `TrayNotifyWnd`.
//! - Los HWND se registran en un estado global para que el hook de panic y el
//!   manejador de Ctrl+C puedan restaurarlos aunque el event loop no llegue a salir.
//! - La restauración es idempotente y verifica la clase antes de llamar a `ShowWindow`,
//!   evitando tocar un HWND reciclado por otro proceso.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, IsWindow, IsWindowVisible, PostMessageW, SW_HIDE,
    SW_SHOW, ShowWindow, WM_CLOSE,
};
use windows::core::BOOL;

const TASK_BAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
const TRAY_NOTIFY_CLASS: &str = "TrayNotifyWnd";

struct Registry {
    app_hwnd: AtomicIsize,
    /// HWND ocultados por nosotros, como `isize`, pendientes de restaurar.
    hidden: Mutex<Vec<isize>>,
    handler_installed: AtomicBool,
}

fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| Registry {
        app_hwnd: AtomicIsize::new(0),
        hidden: Mutex::new(Vec::new()),
        handler_installed: AtomicBool::new(false),
    })
}

/// Asocia el HWND de la app para que el manejador de Ctrl+C pueda pedirle un cierre limpio.
pub fn set_app_window(hwnd: HWND) {
    registry().app_hwnd.store(hwnd.0 as isize, Ordering::SeqCst);
}

pub fn clear_app_window() {
    registry().app_hwnd.store(0, Ordering::SeqCst);
}

/// Instala el hook de panic una sola vez. Restaura la bandeja antes de delegar en el hook previo.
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
            // Síncrono y seguro desde este hilo: deja la bandeja visible de inmediato.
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

/// Oculta todas las ventanas `TrayNotifyWnd` visibles de las barras de tareas.
/// Devuelve cuántas ocultó. Si ya había algunas registradas, las conserva.
pub fn hide_tray() -> usize {
    let mut handles = [HWND::default(); 8];
    let mut count = 0usize;

    // SAFETY: el callback solo escribe en `handles`/`count`, que viven durante la llamada.
    let context = EnumContext {
        handles: handles.as_mut_ptr(),
        capacity: handles.len(),
        count: &mut count,
    };
    let mut context = context;
    // SAFETY: EnumWindows invoca el callback de forma síncrona antes de retornar.
    let _ = unsafe {
        EnumWindows(
            Some(enum_taskbars),
            LPARAM((&mut context as *mut EnumContext<'_>) as isize),
        )
    };

    let found: Vec<HWND> = handles[..count.min(handles.len())].to_vec();
    let found_count = found.len();
    if found_count == 0 {
        return 0;
    }

    {
        let mut hidden = match registry().hidden.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        for hwnd in &found {
            let raw = hwnd.0 as isize;
            if !hidden.contains(&raw) {
                hidden.push(raw);
            }
        }
    }

    for hwnd in found {
        // SAFETY: HWND pertenece a Explorer y fue validado por clase y visibilidad.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
    found_count
}

/// Restaura todas las ventanas ocultadas. Idempotente y seguro de llamar desde Drop,
/// panic hook, manejador de consola o tras volver de `run_native`.
pub fn restore_tray() {
    let handles: Vec<isize> = {
        let mut hidden = match registry().hidden.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        std::mem::take(&mut *hidden)
    };

    for raw in handles {
        if raw == 0 {
            continue;
        }
        let hwnd = HWND(raw as *mut c_void);
        // SAFETY: comprobamos que el HWND siga siendo una ventana viva y de la clase
        // esperada antes de mostrarla; nunca tocamos ventanas ajenas recicladas.
        unsafe {
            if IsWindow(Some(hwnd)).as_bool() && window_class(hwnd) == TRAY_NOTIFY_CLASS {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
        }
    }
}

/// Controlador RAII para la app: conoce el estado deseado y restaura al destruirse.
#[derive(Debug, Default)]
pub struct TrayController {
    hidden: bool,
}

impl TrayController {
    /// Aplica `hide`. Devuelve `Err` si se pidió ocultar pero no se encontró la bandeja.
    pub fn set_hidden(&mut self, hide: bool) -> Result<(), String> {
        if hide {
            if self.hidden {
                return Ok(());
            }
            match hide_tray() {
                0 => Err("no se encontró ninguna ventana TrayNotifyWnd visible".to_owned()),
                _ => {
                    self.hidden = true;
                    Ok(())
                }
            }
        } else {
            if self.hidden {
                restore_tray();
                self.hidden = false;
            }
            Ok(())
        }
    }

    pub fn restore(&mut self) {
        if self.hidden {
            restore_tray();
            self.hidden = false;
        } else {
            // Por si otra ruta (panic hook, etc.) dejó algo pendiente.
            restore_tray();
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.restore();
    }
}

// ---------------------------------------------------------------------------
// Enumeración Win32
// ---------------------------------------------------------------------------

struct EnumContext<'a> {
    handles: *mut HWND,
    capacity: usize,
    count: &'a mut usize,
}

impl EnumContext<'_> {
    fn push(&mut self, hwnd: HWND) {
        if *self.count < self.capacity {
            // SAFETY: `handles` apunta a un array vivo de `capacity` elementos.
            unsafe { *self.handles.add(*self.count) = hwnd };
            *self.count += 1;
        }
    }
}

unsafe extern "system" fn enum_taskbars(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` es el `&mut EnumContext` pasado por `hide_tray` en esta misma llamada.
    let context = unsafe { &mut *(lparam.0 as *mut EnumContext<'_>) };

    // SAFETY: `hwnd` lo proporciona EnumWindows y es válido durante el callback.
    let class = unsafe { window_class(hwnd) };
    if TASK_BAR_CLASSES.contains(&class.as_str()) {
        // SAFETY: EnumChildWindows recorre los hijos de la barra de tareas de forma síncrona.
        let _ = unsafe {
            EnumChildWindows(
                Some(hwnd),
                Some(enum_tray_children),
                LPARAM((context as *mut EnumContext<'_>) as isize),
            )
        };
    }
    BOOL(1) // seguir enumerando
}

unsafe extern "system" fn enum_tray_children(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: mismo contrato que en `enum_taskbars`.
    let context = unsafe { &mut *(lparam.0 as *mut EnumContext<'_>) };

    // SAFETY: `hwnd` es un hijo válido durante el callback.
    unsafe {
        if window_class(hwnd) == TRAY_NOTIFY_CLASS && IsWindowVisible(hwnd).as_bool() {
            context.push(hwnd);
        }
    }
    BOOL(1)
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
}
