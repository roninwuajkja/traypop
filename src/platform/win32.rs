//! Capa Win32 pura (sin egui): ventana, DWM, anclaje, DPI y menú contextual.
//!
//! El acrílico real de Windows 11 no se compone de forma fiable sobre un surface
//! OpenGL (DWM lo trata como opaco). Por eso usamos una ventana auxiliar nativa
//! (sin GPU) con `DWMSBT_TRANSIENTWINDOW`, recortada a la misma silueta redondeada
//! y colocada justo detrás del overlay transparente de eframe. El overlay pinta
//! encima un velo oscuro semitransparente y todo el contenido egui.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMSBT_TRANSIENTWINDOW,
    DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETTASKBARPOS, APPBARDATA, DefSubclassProc,
    SHAppBarMessage, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetWindowLongPtrW, GetWindowRect, HTTRANSPARENT,
    HWND_TOPMOST, IDC_ARROW, LoadCursorW, MF_SEPARATOR, MF_STRING, PostMessageW, RegisterClassExW,
    SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WINDOW_EX_STYLE, WM_ERASEBKGND, WM_NCACTIVATE,
    WM_NCHITTEST, WM_NULL, WNDCLASSEXW, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
    WS_THICKFRAME,
};
use windows::core::{BOOL, PCWSTR, w};

use crate::config::{Anchor, WindowConfig};

/// Rectángulo físico final de la ventana (coordenadas de pantalla).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    ReloadConfig,
    OpenConfig,
    Configure,
    Quit,
}

const MENU_RELOAD: usize = 1;
const MENU_OPEN: usize = 2;
const MENU_QUIT: usize = 3;
const MENU_CONFIGURE: usize = 4;

const ACRYLIC_CLASS_NAME: PCWSTR = w!("TraypopAcrylicBackdrop");

// ---------------------------------------------------------------------------
// Overlay eframe: estilos extendidos y DWM básico
// ---------------------------------------------------------------------------

/// Aplica `WS_EX_TOOLWINDOW | WS_EX_TOPMOST` (fuera de Alt+Tab y barra de tareas)
/// y, opcionalmente, `WS_EX_NOACTIVATE` para comportarse como una barra de sistema.
pub fn configure_window(hwnd: HWND, no_activate: bool) {
    // SAFETY: `hwnd` es la ventana viva creada por eframe/winit.
    unsafe {
        let mut frame_changed = false;

        // Winit deja WS_CAPTION | WS_SYSMENU aunque las decoraciones estén desactivadas
        // (truco para sombras/esquinas de Win11). Eso dibuja un botón cerrar nativo que
        // asoma con fondos translúcidos; lo convertimos en un popup realmente sin marco.
        let current_style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let desired_style = (current_style
            & !(WS_CAPTION.0
                | WS_THICKFRAME.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0
                | WS_SYSMENU.0))
            | WS_POPUP.0;
        if desired_style != current_style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, desired_style as isize);
            frame_changed = true;
        }

        let current = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
        let mut desired = (current | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) & !WS_EX_APPWINDOW;
        if no_activate {
            desired |= WS_EX_NOACTIVATE;
        } else {
            desired &= !WS_EX_NOACTIVATE;
        }
        if desired != current {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired.0 as isize);
            frame_changed = true;
        }

        if frame_changed {
            // SWP_FRAMECHANGED hace que el shell reevalúe estilos (Alt+Tab, foco, marco).
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

/// Evita que Windows pinte una barra de título clásica sobre el overlay cuando el
/// menú contextual nativo activa la ventana (`WM_NCACTIVATE` → `DefWindowProc`).
/// Reenviamos el mensaje con `lParam = -1` ("no repintar el área no cliente") para
/// que winit siga recibiendo el cambio de foco sin dibujar el marco.
unsafe extern "system" fn overlay_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _refdata: usize,
) -> LRESULT {
    // SAFETY: reenvío estándar al procedimiento original de la ventana.
    unsafe {
        if msg == WM_NCACTIVATE {
            DefSubclassProc(hwnd, msg, wparam, LPARAM(-1))
        } else {
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
    }
}

const OVERLAY_SUBCLASS_ID: usize = 0x5442_5254;

/// Instala la subclase del overlay (idempotente por ventana).
pub fn install_overlay_subclass(hwnd: HWND) {
    // SAFETY: `hwnd` es la ventana viva de la app; el callback vive toda la ejecución.
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(overlay_subclass_proc), OVERLAY_SUBCLASS_ID, 0);
    }
}

/// Atributos DWM del overlay transparente: modo oscuro y sin borde de sistema.
/// El material acrílico (si está activo) lo aporta `AcrylicBackdrop` por detrás.
pub fn apply_overlay_dwm(hwnd: HWND) {
    // SAFETY: todas las llamadas pasan punteros a locales válidos con su tamaño exacto.
    unsafe {
        let dark_mode = BOOL::from(true);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_mode as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        );
        let border = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }
}

// ---------------------------------------------------------------------------
// Ventana auxiliar de acrílico nativo (DWM system backdrop)
// ---------------------------------------------------------------------------

static ACRYLIC_CLASS_REGISTERED: OnceLock<bool> = OnceLock::new();

unsafe extern "system" fn acrylic_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        // El overlay (encima) recibe el ratón; esta ventana nunca intercepta clics.
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        // Sin fondo GDI: pinta DWM; evita parpadeos al redimensionar.
        WM_ERASEBKGND => LRESULT(1),
        // SAFETY: reenvío estándar al procedimiento por defecto.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn ensure_acrylic_class(instance: HINSTANCE) -> bool {
    *ACRYLIC_CLASS_REGISTERED.get_or_init(|| {
        // SAFETY: carga de cursor estándar y registro de una clase propia con WndProc válido.
        unsafe {
            let Ok(cursor) = LoadCursorW(None, IDC_ARROW) else {
                return false;
            };
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(acrylic_wndproc),
                hInstance: instance,
                hCursor: cursor,
                lpszClassName: ACRYLIC_CLASS_NAME,
                ..Default::default()
            };
            RegisterClassExW(&class) != 0
        }
    })
}

fn create_acrylic_window(placement: &Placement) -> Result<HWND, String> {
    // SAFETY: GetModuleHandleW(None) devuelve el módulo del ejecutable actual.
    let module = unsafe { GetModuleHandleW(None) }.map_err(|e| e.to_string())?;
    let instance = HINSTANCE(module.0);
    if !ensure_acrylic_class(instance) {
        return Err("RegisterClassExW falló para la clase del acrílico".to_owned());
    }

    // SAFETY: clase registrada, parámetros válidos; la ventana nace oculta (sin WS_VISIBLE).
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            ACRYLIC_CLASS_NAME,
            w!("traypop Acrylic Material"),
            WS_POPUP,
            placement.x,
            placement.y,
            placement.width,
            placement.height,
            None,
            None,
            Some(instance),
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW: {e}"))?;

    // SAFETY: `hwnd` es una ventana propia recién creada.
    unsafe {
        let backdrop = DWMSBT_TRANSIENTWINDOW; // acrílico
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
            size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let dark = BOOL::from(true);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        );

        // El marco de cristal extendido (-1) hace que el material cubra todo el cliente.
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    Ok(hwnd)
}

/// Material acrílico nativo colocado justo detrás del overlay de eframe.
#[derive(Debug, Default)]
pub struct AcrylicBackdrop {
    hwnd: Option<HWND>,
    visible: bool,
    error_logged: bool,
}

impl AcrylicBackdrop {
    pub fn new() -> Self {
        Self::default()
    }

    /// `true` solo si el material está creado y visible (para elegir el alfa del velo).
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Crea (si hace falta), redimensiona con la misma silueta que el overlay y coloca
    /// el material directamente debajo de `overlay` en el orden Z.
    ///
    /// Con acrílico nativo la silueta la controla DWM (redondeo del sistema ≈ 8 px
    /// lógicos o esquinas rectas si `corner_radius_points < 2`); el overlay usa el
    /// mismo radio efectivo para que el velo y el borde coincidan.
    pub fn sync(
        &mut self,
        overlay: HWND,
        placement: &Placement,
        corner_radius_points: f32,
    ) -> Result<(), String> {
        if self.hwnd.is_none() {
            match create_acrylic_window(placement) {
                Ok(hwnd) => self.hwnd = Some(hwnd),
                Err(err) => {
                    self.visible = false;
                    return Err(err);
                }
            }
        }
        let Some(material) = self.hwnd else {
            return Err("ventana de acrílico no disponible".to_owned());
        };

        // SAFETY: ambas ventanas son propias y viven durante la llamada.
        unsafe {
            let corner = if corner_radius_points < 2.0 {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_ROUND
            };
            let _ = DwmSetWindowAttribute(
                material,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );

            if !self.visible {
                let _ = ShowWindow(material, SW_SHOWNOACTIVATE);
            }
            // Insertar después de `overlay` = quedar inmediatamente por debajo de él.
            let result = SetWindowPos(
                material,
                Some(overlay),
                placement.x,
                placement.y,
                placement.width,
                placement.height,
                SWP_NOACTIVATE,
            );
            match result {
                Ok(()) => {
                    self.visible = true;
                    self.error_logged = false;
                    Ok(())
                }
                Err(err) => {
                    self.visible = false;
                    Err(format!("SetWindowPos (acrílico): {err}"))
                }
            }
        }
    }

    /// Oculta el material (modo `acrylic = false` o apagado).
    pub fn hide(&mut self) {
        if let Some(material) = self.hwnd {
            // SAFETY: ventana propia.
            unsafe {
                let _ = ShowWindow(material, SW_HIDE);
            }
        }
        self.visible = false;
    }

    /// Registra el error una sola vez por consola (sin spamear en cada revisión periódica).
    pub fn log_error_once(&mut self, error: &str) {
        if !self.error_logged {
            self.error_logged = true;
            eprintln!("traypop: acrílico nativo no disponible: {error}");
        }
    }
}

impl Drop for AcrylicBackdrop {
    fn drop(&mut self) {
        if let Some(material) = self.hwnd.take() {
            // SAFETY: ventana propia creada por este proceso.
            unsafe {
                let _ = DestroyWindow(material);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Anclaje, DPI y área de trabajo
// ---------------------------------------------------------------------------

/// Calcula el rectángulo físico objetivo para la pantalla primaria.
/// `width`/`height` son puntos lógicos (96 DPI) y se escalan según el DPI real.
/// `extra_height` es la altura adicional del panel desplegable (0 si está cerrado);
/// la ventana crece hacia arriba manteniendo fijo el borde inferior.
pub fn compute_placement(
    hwnd: HWND,
    cfg: &WindowConfig,
    extra_height: f32,
) -> Result<Placement, String> {
    // SAFETY: llamadas de consulta sin punteros persistentes; `hwnd` es una ventana viva.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err("GetMonitorInfoW falló para el monitor primario".to_owned());
        }

        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let area = match cfg.anchor {
            Anchor::WorkArea => effective_work_area(info.rcWork, info.rcMonitor),
            Anchor::Screen => info.rcMonitor,
        };
        Ok(placement_for_area(area, cfg, scale, extra_height))
    }
}

/// Área de trabajo efectiva y monitor primario, en píxeles físicos.
pub fn primary_work_area() -> Result<(RECT, RECT), String> {
    // SAFETY: consultas GDI sin punteros persistentes.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err("GetMonitorInfoW falló para el monitor primario".to_owned());
        }
        Ok((
            effective_work_area(info.rcWork, info.rcMonitor),
            info.rcMonitor,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy)]
pub struct DrawerGeometry {
    pub placement: Placement,
    pub work_area: RECT,
}

/// Calcula el rectángulo físico del panel desplegable anclado a una esquina del área
/// de trabajo primaria. `width/height/margin` están en puntos lógicos (96 DPI).
pub fn drawer_geometry(
    hwnd: HWND,
    corner: DrawerCorner,
    width_points: f32,
    height_points: f32,
    margin_points: f32,
) -> Result<DrawerGeometry, String> {
    let (work, _) = primary_work_area()?;
    // SAFETY: `hwnd` es la ventana viva de la app.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let work_w = (work.right - work.left).max(1);
    let work_h = (work.bottom - work.top).max(1);
    let width = ((width_points * scale).round() as i32).clamp(1, work_w);
    let height = ((height_points * scale).round() as i32).clamp(1, work_h);
    let margin = (margin_points * scale).round() as i32;

    let x = match corner {
        DrawerCorner::TopLeft | DrawerCorner::BottomLeft => work.left + margin,
        DrawerCorner::TopRight | DrawerCorner::BottomRight => work.right - margin - width,
    };
    let y = match corner {
        DrawerCorner::TopLeft | DrawerCorner::TopRight => work.top + margin,
        DrawerCorner::BottomLeft | DrawerCorner::BottomRight => work.bottom - margin - height,
    };
    let x = x.clamp(work.left, (work.right - width).max(work.left));
    let y = y.clamp(work.top, (work.bottom - height).max(work.top));
    Ok(DrawerGeometry {
        placement: Placement {
            x,
            y,
            width,
            height,
        },
        work_area: work,
    })
}

/// Alto lógico máximo disponible para un panel en el área de trabajo primaria.
pub fn max_drawer_height_points(hwnd: HWND, margin_points: f32) -> f32 {
    let Ok((work, _)) = primary_work_area() else {
        return 600.0;
    };
    // SAFETY: consulta DPI de una ventana viva.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let available = (work.bottom - work.top) as f32 / scale - margin_points * 2.0 - 10.0;
    available.max(180.0)
}

/// Aplica un rectángulo físico concreto (animaciones, panel) sin activar la ventana.
pub fn apply_placement(hwnd: HWND, placement: &Placement, show: bool) -> Result<(), String> {
    let mut flags = SWP_NOACTIVATE;
    if show {
        flags |= SWP_SHOWWINDOW;
    }
    // SAFETY: `hwnd` es una ventana viva; SetWindowPos sólo mueve/redimensiona.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            placement.x,
            placement.y,
            placement.width,
            placement.height,
            flags,
        )
    }
    .map_err(|e| format!("SetWindowPos falló: {e}"))
}

/// Variante sin HWND (DPI del sistema) para la posición inicial antes de crear la ventana.
/// Devuelve coordenadas lógicas para `ViewportBuilder::with_position`.
pub fn initial_logical_position(cfg: &WindowConfig) -> Option<(f32, f32)> {
    // SAFETY: consultas Win32 sin estado.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let dpi = GetDpiForSystem();
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let area = match cfg.anchor {
            Anchor::WorkArea => effective_work_area(info.rcWork, info.rcMonitor),
            Anchor::Screen => info.rcMonitor,
        };
        let p = placement_for_area(area, cfg, scale, 0.0);
        Some((p.x as f32 / scale, p.y as f32 / scale))
    }
}

/// El área de trabajo que reporta Windows incluye la franja de una barra de tareas
/// auto-oculta. `SHAppBarMessage(ABM_GETTASKBARPOS)` devuelve su posición persistente,
/// así que recortamos el área para que el widget quede por encima y no la active al hover.
fn effective_work_area(work: RECT, monitor: RECT) -> RECT {
    // SAFETY: APPBARDATA es un struct POD inicializado con su tamaño real.
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        ..Default::default()
    };
    let ok = unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) };
    if ok == 0 {
        return work;
    }

    let bar = data.rc;
    let valid = bar.right > bar.left
        && bar.bottom > bar.top
        && bar.left >= monitor.left
        && bar.right <= monitor.right
        && bar.top >= monitor.top
        && bar.bottom <= monitor.bottom;
    if !valid {
        return work;
    }

    let mut adjusted = work;
    match data.uEdge {
        ABE_BOTTOM if bar.top > work.top && bar.top < work.bottom => adjusted.bottom = bar.top,
        ABE_TOP if bar.bottom > work.top && bar.bottom < work.bottom => adjusted.top = bar.bottom,
        ABE_LEFT if bar.right > work.left && bar.right < work.right => adjusted.left = bar.right,
        ABE_RIGHT if bar.left > work.left && bar.left < work.right => adjusted.right = bar.left,
        _ => {}
    }
    adjusted
}

fn placement_for_area(area: RECT, cfg: &WindowConfig, scale: f32, extra_height: f32) -> Placement {
    let width = (cfg.width * scale).round().max(1.0) as i32;
    let height = ((cfg.height + extra_height.max(0.0)) * scale)
        .round()
        .max(1.0) as i32;
    let margin_x = (cfg.margin_x * scale).round() as i32;
    let margin_y = (cfg.margin_y * scale).round() as i32;

    let area_width = (area.right - area.left).max(1);
    let area_height = (area.bottom - area.top).max(1);
    // Si la configuración excede el área, se ancla al borde sin desbordar por la izquierda.
    let x = (area.right - margin_x - width).max(area.left);
    let y = (area.bottom - margin_y - height).max(area.top);

    Placement {
        x,
        y,
        width: width.min(area_width),
        height: height.min(area_height),
    }
}

/// Coloca la ventana con precisión física, siempre encima y sin activarla.
pub fn place_window(
    hwnd: HWND,
    cfg: &WindowConfig,
    extra_height: f32,
) -> Result<Placement, String> {
    let placement = compute_placement(hwnd, cfg, extra_height)?;
    // SAFETY: `hwnd` es una ventana viva; SetWindowPos es la única llamada mutadora.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            placement.x,
            placement.y,
            placement.width,
            placement.height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
        .map_err(|e| format!("SetWindowPos falló: {e}"))?;
    }
    Ok(placement)
}

/// Muestra u oculta el overlay (y con él el acrílico) sin destruir el event loop.
pub fn set_overlay_visible(hwnd: HWND, visible: bool) {
    // SAFETY: `hwnd` es la ventana viva de la app.
    unsafe {
        if visible {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        } else {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Comprueba si la ventana real sigue ocupando el rectángulo objetivo (cambios de DPI,
/// resolución, área de trabajo o tamaño configurado).
pub fn placement_is_current(hwnd: HWND, cfg: &WindowConfig, extra_height: f32) -> bool {
    let Ok(target) = compute_placement(hwnd, cfg, extra_height) else {
        return false;
    };
    let mut actual = RECT::default();
    // SAFETY: `hwnd` es una ventana viva y `actual` es un local válido.
    let ok = unsafe { GetWindowRect(hwnd, &mut actual) };
    if ok.is_err() {
        return false;
    }
    actual.left == target.x
        && actual.top == target.y
        && (actual.right - actual.left) == target.width
        && (actual.bottom - actual.top) == target.height
}

// ---------------------------------------------------------------------------
// Menú contextual nativo
// ---------------------------------------------------------------------------

/// Menú contextual nativo (Win32). Bloquea mientras está abierto, igual que cualquier
/// menú de sistema; se cierra con Escape o clic fuera.
pub fn show_context_menu(hwnd: HWND, lang: crate::i18n::Lang) -> Option<MenuAction> {
    let label = |es: &'static str, en: &'static str| -> Vec<u16> {
        crate::i18n::tr(lang, es, en)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    };
    // SAFETY: creación, uso y destrucción del HMENU en la misma función; el HWND es vivo.
    unsafe {
        let menu = CreatePopupMenu().ok()?;

        let reload = label("Recargar configuración", "Reload configuration");
        let configure = label("Configurar panel…", "Configure panel…");
        let open = label("Abrir config.toml", "Open config.toml");
        let quit = label("Salir", "Quit");
        let _ = AppendMenuW(menu, MF_STRING, MENU_RELOAD, PCWSTR(reload.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_CONFIGURE, PCWSTR(configure.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, PCWSTR(open.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR(quit.as_ptr()));

        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor).is_err() {
            let _ = DestroyMenu(menu);
            return None;
        }

        // Requisito documentado de TrackPopupMenu: la ventana debe estar en primer plano
        // para que el menú se cierre correctamente al hacer clic fuera.
        let _ = SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            cursor.x,
            cursor.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);

        match selected.0 as usize {
            MENU_RELOAD => Some(MenuAction::ReloadConfig),
            MENU_OPEN => Some(MenuAction::OpenConfig),
            MENU_CONFIGURE => Some(MenuAction::Configure),
            MENU_QUIT => Some(MenuAction::Quit),
            _ => None,
        }
    }
}

/// Abre `config.toml` en el Bloc de notas para edición rápida.
pub fn open_in_notepad(path: &Path) {
    let _ = Command::new("notepad.exe").arg(path).spawn();
}

/// Extrae el HWND nativo de un `CreationContext` de eframe (vía raw-window-handle).
pub fn hwnd_from_creation_context(cc: &eframe::CreationContext<'_>) -> Option<HWND> {
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};

    let handle = cc.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(HWND(win32.hwnd.get() as *mut c_void)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_window_cfg() -> WindowConfig {
        WindowConfig {
            width: 400.0,
            height: 60.0,
            margin_x: 10.0,
            margin_y: 8.0,
            ..WindowConfig::default()
        }
    }

    #[test]
    fn placement_anchors_bottom_right_with_margins() {
        let area = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let p = placement_for_area(area, &base_window_cfg(), 1.0, 0.0);
        assert_eq!(
            p,
            Placement {
                x: 1510,
                y: 972,
                width: 400,
                height: 60
            }
        );
    }

    #[test]
    fn panel_extra_height_grows_upward_and_keeps_bottom_fixed() {
        let area = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1392,
        };
        let bar = placement_for_area(area, &base_window_cfg(), 1.0, 0.0);
        let panel = placement_for_area(area, &base_window_cfg(), 1.0, 360.0);
        assert_eq!(panel.x, bar.x);
        assert_eq!(panel.width, bar.width);
        assert_eq!(panel.height, bar.height + 360);
        assert_eq!(panel.y + panel.height, bar.y + bar.height);
    }

    #[test]
    fn placement_scales_with_dpi() {
        let area = RECT {
            left: 0,
            top: 0,
            right: 3840,
            bottom: 2080,
        };
        let p = placement_for_area(area, &base_window_cfg(), 2.0, 0.0);
        assert_eq!(
            p,
            Placement {
                x: 3020,
                y: 1944,
                width: 800,
                height: 120
            }
        );
    }

    #[test]
    fn placement_never_overflows_left_or_top() {
        let area = RECT {
            left: 100,
            top: 50,
            right: 500,
            bottom: 250,
        };
        let cfg = WindowConfig {
            width: 800.0,
            height: 400.0,
            ..WindowConfig::default()
        };
        let p = placement_for_area(area, &cfg, 1.0, 0.0);
        assert_eq!(
            p,
            Placement {
                x: 100,
                y: 50,
                width: 400,
                height: 200
            }
        );
    }
}
