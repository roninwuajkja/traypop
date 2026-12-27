//! Ocultación/restauración segura de la bandeja del sistema de Windows.
//!
//! En Windows 11 los iconos (red, volumen…), el reloj/fecha y el chevron de la
//! bandeja se dibujan en el contenido XAML de la barra de tareas, así que ocultar
//! `TrayNotifyWnd` con `ShowWindow` no los quita de la pantalla. En su lugar se
//! recorta la región de la ventana `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` para
//! excluir exactamente el rectángulo de `TrayNotifyWnd`: el resto de la barra
//! (Inicio, búsqueda, apps) sigue funcionando, pero la bandeja desaparece.
//!
//! Reglas de diseño:
//! - Solo se tocan barras de tareas cuya clase sea exactamente `Shell_TrayWnd` o
//!   `Shell_SecondaryTrayWnd` y que tengan un hijo `TrayNotifyWnd` con geometría válida.
//! - Los HWND recortados se registran en un estado global para que el hook de panic,
//!   el manejador de Ctrl+C y `Drop` restauren la región aunque el event loop no salga.
//! - La restauración es idempotente y verifica la clase antes de llamar a `SetWindowRgn`,
//!   evitando tocar un HWND reciclado por otro proceso.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, EqualRgn, GetWindowRgn, HGDIOBJ, HRGN, RGN_DIFF,
    RGN_ERROR, SetWindowRgn,
};
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetWindowRect, IsWindow, PostMessageW, WM_CLOSE,
};
use windows::core::BOOL;

const TASK_BAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
const TRAY_NOTIFY_CLASS: &str = "TrayNotifyWnd";

/// Firma relativa del recorte: `[ancho, alto, left, top, right, bottom]` de la
/// bandeja dentro de la ventana de la barra de tareas. No cambia cuando la barra
/// se desliza al ocultarse/mostrarse (auto-hide), sí con la resolución o el layout.
type CutSignature = [i32; 6];

#[derive(Debug, Clone, Copy)]
struct HiddenTaskbar {
    hwnd: isize,
    signature: CutSignature,
}

struct Registry {
    app_hwnd: AtomicIsize,
    /// `true` mientras la ocultación esté pedida (aunque no se encontrara la barra aún).
    active: AtomicBool,
    /// Barras de tareas recortadas por nosotros, pendientes de restaurar.
    hidden: Mutex<Vec<HiddenTaskbar>>,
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

fn hidden_list() -> std::sync::MutexGuard<'static, Vec<HiddenTaskbar>> {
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

/// Activa la ocultación y recorta las barras de tareas presentes. Devuelve cuántas
/// quedaron recortadas. Si no hay ninguna (p. ej. Explorer reiniciándose) la
/// ocultación queda activa para que `ensure_hidden` lo reintente.
pub fn hide_tray() -> usize {
    registry().active.store(true, Ordering::SeqCst);
    apply_hidden_layout()
}

/// Reaplica el recorte mientras la ocultación siga activa: cubre un reinicio de
/// Explorer, un cambio de resolución/DPI o un layout que Explorer haya recreado.
/// No hace nada si la ocultación no está activa.
pub fn ensure_hidden() -> usize {
    if !registry().active.load(Ordering::SeqCst) {
        return 0;
    }
    apply_hidden_layout()
}

/// Limpia un recorte que haya quedado de una ejecución anterior terminada a la
/// fuerza (kill). Solo quita regiones que coincidan exactamente con el recorte de
/// la bandeja actual, así que no toca regiones ajenas.
pub fn clear_stale_cut() -> usize {
    let mut cleared = 0;
    for geometry in collect_taskbars() {
        if region_matches_cut(geometry.hwnd, geometry.signature) {
            // SAFETY: la ventana es una barra de tareas viva y su región es nuestro recorte.
            let result = unsafe { SetWindowRgn(geometry.hwnd, None, true) };
            if result != 0 {
                cleared += 1;
            }
        }
    }
    cleared
}

/// Restaura todas las barras recortadas. Idempotente y seguro de llamar desde Drop,
/// panic hook, manejador de consola o tras volver de `run_native`.
pub fn restore_tray() {
    registry().active.store(false, Ordering::SeqCst);
    let handles: Vec<isize> = {
        let mut hidden = hidden_list();
        hidden.drain(..).map(|entry| entry.hwnd).collect()
    };

    for raw in handles {
        if raw == 0 {
            continue;
        }
        let hwnd = HWND(raw as *mut c_void);
        // SAFETY: comprobamos que el HWND siga siendo una ventana viva de la clase
        // esperada antes de tocar su región; nunca tocamos ventanas ajenas recicladas.
        unsafe {
            if IsWindow(Some(hwnd)).as_bool()
                && TASK_BAR_CLASSES.contains(&window_class(hwnd).as_str())
            {
                let _ = SetWindowRgn(hwnd, None, true);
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
    /// Aplica `hide`. Devuelve `Err` si se pidió ocultar y no se encontró la bandeja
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
                    "no se encontró la bandeja del sistema (Shell_TrayWnd / TrayNotifyWnd)"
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

    /// Reintenta/aplica el recorte si sigue activo (llamar periódicamente mientras `hidden`).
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
// Geometría y enumeración Win32
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct TaskbarGeometry {
    hwnd: HWND,
    signature: CutSignature,
}

/// Firma relativa del rectángulo de `TrayNotifyWnd` dentro de la barra de tareas.
/// `None` si la bandeja no tiene área útil o cubre toda la barra.
fn hole_signature(tray: RECT, notify: RECT) -> Option<CutSignature> {
    let width = tray.right - tray.left;
    let height = tray.bottom - tray.top;
    if width <= 0 || height <= 0 {
        return None;
    }
    let left = (notify.left - tray.left).clamp(0, width);
    let top = (notify.top - tray.top).clamp(0, height);
    let right = (notify.right - tray.left).clamp(0, width);
    let bottom = (notify.bottom - tray.top).clamp(0, height);
    if right <= left
        || bottom <= top
        || (left == 0 && top == 0 && right == width && bottom == height)
    {
        return None;
    }
    Some([width, height, left, top, right, bottom])
}

/// Crea la región `rect completa − rect de la bandeja` (el llamador es dueño hasta
/// pasarla a `SetWindowRgn` con éxito).
fn cut_region(signature: CutSignature) -> Option<HRGN> {
    let [width, height, left, top, right, bottom] = signature;
    // SAFETY: CreateRectRgn solo asigna regiones GDI locales; las coordenadas son válidas.
    let full = unsafe { CreateRectRgn(0, 0, width, height) };
    let hole = unsafe { CreateRectRgn(left, top, right, bottom) };
    if full.0.is_null() || hole.0.is_null() {
        delete_region(full);
        delete_region(hole);
        return None;
    }
    // SAFETY: ambas regiones son válidas y `full` es el destino de la combinación.
    let combined = unsafe { CombineRgn(Some(full), Some(full), Some(hole), RGN_DIFF) };
    delete_region(hole);
    if combined == RGN_ERROR {
        delete_region(full);
        return None;
    }
    Some(full)
}

fn delete_region(region: HRGN) {
    if !region.0.is_null() {
        // SAFETY: `region` es una región GDI creada por nosotros y no pertenece a ninguna ventana.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(region.0));
        }
    }
}

/// `true` si la ventana tiene exactamente la región de recorte indicada.
fn region_matches_cut(hwnd: HWND, signature: CutSignature) -> bool {
    let Some(expected) = cut_region(signature) else {
        return false;
    };
    // SAFETY: CreateRectRgn devuelve una región GDI local válida.
    let actual = unsafe { CreateRectRgn(0, 0, 0, 0) };
    if actual.0.is_null() {
        delete_region(expected);
        return false;
    }
    // SAFETY: `hwnd` es una ventana viva y `actual` es una región GDI válida.
    let kind = unsafe { GetWindowRgn(hwnd, actual) };
    // SAFETY: ambas regiones son válidas.
    let matches = kind != RGN_ERROR && unsafe { EqualRgn(actual, expected) }.as_bool();
    delete_region(actual);
    delete_region(expected);
    matches
}

fn apply_hidden_layout() -> usize {
    let geometries = collect_taskbars();
    let mut hidden = hidden_list();
    let mut next: Vec<HiddenTaskbar> = Vec::with_capacity(geometries.len());

    for geometry in geometries {
        let raw = geometry.hwnd.0 as isize;
        let tracked = hidden.iter().any(|entry| entry.hwnd == raw);
        let already = tracked
            && hidden.iter().any(|entry| {
                entry.hwnd == raw
                    && entry.signature == geometry.signature
                    && region_matches_cut(geometry.hwnd, geometry.signature)
            });
        if already {
            next.push(HiddenTaskbar {
                hwnd: raw,
                signature: geometry.signature,
            });
            continue;
        }
        let applied = match cut_region(geometry.signature) {
            Some(region) => {
                // SAFETY: `geometry.hwnd` es una barra de tareas viva y `region` está recién creada.
                let ok = unsafe { SetWindowRgn(geometry.hwnd, Some(region), true) } != 0;
                if !ok {
                    // Si SetWindowRgn falla, el sistema no toma posesión de la región.
                    delete_region(region);
                }
                ok
            }
            None => false,
        };
        if applied || tracked {
            next.push(HiddenTaskbar {
                hwnd: raw,
                signature: geometry.signature,
            });
        }
    }

    *hidden = next;
    hidden.len()
}

fn collect_taskbars() -> Vec<TaskbarGeometry> {
    let mut items: Vec<TaskbarGeometry> = Vec::new();
    // SAFETY: EnumWindows invoca el callback de forma síncrona con un puntero válido a `items`.
    let _ = unsafe {
        EnumWindows(
            Some(enum_taskbars),
            LPARAM((&mut items as *mut Vec<TaskbarGeometry>) as isize),
        )
    };
    items
}

struct NotifySearch {
    hwnd: HWND,
}

unsafe extern "system" fn enum_taskbars(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` es el `&mut Vec<TaskbarGeometry>` pasado por `collect_taskbars`.
    let items = unsafe { &mut *(lparam.0 as *mut Vec<TaskbarGeometry>) };

    // SAFETY: `hwnd` lo proporciona EnumWindows y sigue siendo válido durante el callback.
    let class = unsafe { window_class(hwnd) };
    if TASK_BAR_CLASSES.contains(&class.as_str()) {
        let mut search = NotifySearch {
            hwnd: HWND::default(),
        };
        // SAFETY: EnumChildWindows recorre los hijos de la barra de tareas de forma síncrona.
        let _ = unsafe {
            EnumChildWindows(
                Some(hwnd),
                Some(find_notify),
                LPARAM((&mut search as *mut NotifySearch) as isize),
            )
        };
        if let (Some(tray), Some(notify)) = (window_rect(hwnd), window_rect(search.hwnd))
            && let Some(signature) = hole_signature(tray, notify)
        {
            items.push(TaskbarGeometry { hwnd, signature });
        }
    }
    BOOL(1) // seguir enumerando
}

unsafe extern "system" fn find_notify(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: mismo contrato que en `enum_taskbars`.
    let search = unsafe { &mut *(lparam.0 as *mut NotifySearch) };

    // SAFETY: `hwnd` es un hijo válido durante el callback.
    unsafe {
        if window_class(hwnd) == TRAY_NOTIFY_CLASS {
            search.hwnd = hwnd;
            return BOOL(0); // encontrado: detener la enumeración de hijos
        }
    }
    BOOL(1)
}

fn window_rect(hwnd: HWND) -> Option<RECT> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: `hwnd` proviene de la enumeración y `rect` es un local válido.
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    (rect.right > rect.left && rect.bottom > rect.top).then_some(rect)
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
    fn hole_signature_is_relative_to_the_taskbar() {
        let tray = RECT {
            left: 0,
            top: 1392,
            right: 2560,
            bottom: 1440,
        };
        let notify = RECT {
            left: 2282,
            top: 1392,
            right: 2560,
            bottom: 1440,
        };
        assert_eq!(
            hole_signature(tray, notify),
            Some([2560, 48, 2282, 0, 2560, 48])
        );
        // Auto-hide mueve la barra fuera de pantalla: la firma relativa no cambia.
        let moved = RECT {
            left: 0,
            top: 1438,
            right: 2560,
            bottom: 1486,
        };
        let moved_notify = RECT {
            left: 2282,
            top: 1438,
            right: 2560,
            bottom: 1486,
        };
        assert_eq!(
            hole_signature(tray, notify),
            hole_signature(moved, moved_notify)
        );
        // Una bandeja que cubre toda la barra o sin área útil no se recorta.
        assert_eq!(hole_signature(tray, tray), None);
        let outside = RECT {
            left: 3000,
            top: 1392,
            right: 3100,
            bottom: 1440,
        };
        assert_eq!(hole_signature(tray, outside), None);
    }
}
