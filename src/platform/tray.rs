use std::{
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicIsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetDC, GetPixel,
            PAINTSTRUCT, ReleaseDC, SetWindowRgn,
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            Console::{
                CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT,
                CTRL_SHUTDOWN_EVENT, SetConsoleCtrlHandler,
            },
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Accessibility::{
                CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_AutomationIdPropertyId,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, PCWSTR, w},
};
struct Registry {
    app_hwnd: AtomicIsize,
    handler_installed: AtomicBool,
}
fn registry() -> &'static Registry {
    static STATE: Registry = Registry {
        app_hwnd: AtomicIsize::new(0),
        handler_installed: AtomicBool::new(false),
    };
    &STATE
}

/// Asocia el HWND de la app para que el manejador de Ctrl+C pueda pedirle un cierre limpio.
pub fn set_app_window(hwnd: HWND) {
    registry().app_hwnd.store(hwnd.0 as isize, Ordering::SeqCst);
}

pub fn clear_app_window() {
    registry().app_hwnd.store(0, Ordering::SeqCst);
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

pub fn clear_stale_hide() -> usize {
    let mut restored = 0;
    for hwnd in collect_taskbars() {
        // Recover bars hidden by 0.3.x, even after a forced exit.
        unsafe {
            let legacy = w!("traypop.taskbar_hidden");
            if !GetPropW(hwnd, legacy).0.is_null() {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = RemovePropW(hwnd, legacy);
                restored += 1;
            }
        }
        let old = w!("traypop.tray_clip_v1");
        if unsafe { !GetPropW(hwnd, old).0.is_null() && SetWindowRgn(hwnd, None, true) != 0 } {
            unsafe {
                let _ = RemovePropW(hwnd, old);
            }
            restored += 1;
        }
    }
    restored
}

fn collect_taskbars() -> Vec<HWND> {
    let mut items = Vec::new();
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut after = None;
        while let Ok(hwnd) = unsafe { FindWindowExW(None, after, class, PCWSTR::null()) } {
            items.push(hwnd);
            after = Some(hwnd);
        }
    }
    items
}

#[derive(Clone, PartialEq)]
struct Mask {
    parent: isize,
    rect: RECT,
    color: COLORREF,
}

fn target(class: &str, name: &str) -> bool {
    if !matches!(
        class,
        "SystemTray.AccentButton"
            | "SystemTray.OmniButtonLeft"
            | "SystemTray.OmniButtonRight"
            | "SystemTray.OmniButton"
            | "SystemTray.OmniButtonCenter"
    ) {
        return false;
    }
    let name = name.trim_start().to_lowercase();
    [
        "red",
        "network",
        "wi-fi",
        "ethernet",
        "volumen",
        "volume",
        "sonido",
        "sound",
        "reloj",
        "clock",
        "fecha y hora",
        "date and time",
    ]
    .iter()
    .any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', ':', ',', '\n', '\r']))
    })
}
fn local_rect(bar: RECT, icon: RECT) -> Option<RECT> {
    let h = bar.bottom - bar.top;
    let width = icon.right - icon.left;
    if h < 20
        || width < 8
        || width > h * 4
        || icon.left < bar.left
        || icon.right > bar.right
        || icon.top < bar.top
        || icon.bottom > bar.bottom
        || icon.bottom - icon.top < h / 2
    {
        return None;
    }
    Some(RECT {
        left: icon.left - bar.left,
        top: icon.top - bar.top + 3,
        right: icon.right - bar.left,
        bottom: icon.bottom - bar.top - 2,
    })
}
fn scan(a: &IUIAutomation, bar: HWND, bounds: RECT) -> windows::core::Result<Vec<Mask>> {
    let mut result = Vec::new();
    // Only read the blank top inset of a recognized taskbar control.
    unsafe {
        let root = a.ElementFromHandle(bar)?;
        let condition =
            a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &"SystemTrayIcon".into())?;
        let children = root.FindAll(TreeScope_Descendants, &condition)?;
        for index in 0..children.Length()? {
            let element = children.GetElement(index)?;
            if !target(
                &String::from_utf16_lossy(&element.CurrentClassName()?),
                &String::from_utf16_lossy(&element.CurrentName()?),
            ) {
                continue;
            }
            let icon = element.CurrentBoundingRectangle()?;
            let Some(rect) = local_rect(bounds, icon) else {
                continue;
            };
            let point = POINT {
                x: (icon.left + icon.right) / 2,
                y: icon.top + 2,
            };
            if GetAncestor(WindowFromPoint(point), GA_ROOT) != bar {
                continue;
            }
            let dc = GetDC(None);
            if dc.0.is_null() {
                continue;
            }
            let color = GetPixel(dc, point.x, point.y);
            let _ = ReleaseDC(None, dc);
            if color.0 != u32::MAX {
                result.push(Mask {
                    parent: bar.0 as isize,
                    rect,
                    color,
                });
            }
        }
    }
    Ok(result)
}
fn monitor(ctx: eframe::egui::Context, stop: mpsc::Receiver<()>, tx: mpsc::Sender<Vec<Mask>>) {
    // Keep UI Automation calls outside the thread that owns the windows.
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        if let Ok(a) =
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        {
            let mut previous = Vec::new();
            let mut last_layout = Vec::new();
            let mut checked = Instant::now();
            loop {
                let mut layout = Vec::new();
                for bar in collect_taskbars() {
                    let mut b = RECT::default();
                    if GetWindowRect(bar, &mut b).is_ok() && IsWindowVisible(bar).as_bool() {
                        let point = POINT {
                            x: b.right - 16,
                            y: (b.top + b.bottom) / 2,
                        };
                        if GetAncestor(WindowFromPoint(point), GA_ROOT) == bar {
                            layout.push((bar, b));
                        }
                    }
                }
                if layout != last_layout
                    || (!layout.is_empty() && checked.elapsed() >= Duration::from_secs(2))
                {
                    let mut next = Vec::new();
                    for &(bar, b) in &layout {
                        if let Ok(items) = scan(&a, bar, b) {
                            next.extend(items);
                        }
                    }
                    if next != previous {
                        if tx.send(next.clone()).is_err() {
                            break;
                        }
                        previous = next;
                        ctx.request_repaint();
                    }
                    checked = Instant::now();
                    last_layout = layout;
                }
                if !matches!(
                    stop.recv_timeout(Duration::from_millis(160)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        }
        CoUninitialize();
    }
}
const CLASS: PCWSTR = w!("traypop.SystemControlMask");
unsafe extern "system" fn paint(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_PAINT {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let brush = CreateSolidBrush(COLORREF(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32));
            FillRect(dc, &ps.rcPaint, brush);
            let _ = DeleteObject(brush.into());
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        if msg == WM_MOUSEACTIVATE {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
struct Cover(HWND);
impl Drop for Cover {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
fn cover(mask: &Mask) -> Option<Cover> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    // Child windows follow Explorer during auto-hide. No changes to its region.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).ok()?.0);
        if !*REGISTERED.get_or_init(|| {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(paint),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            }) != 0
        }) {
            return None;
        }
        let parent = HWND(mask.parent as *mut c_void);
        // A delayed result may refer to a handle recycled by Explorer.
        if !collect_taskbars().contains(&parent) {
            return None;
        }
        let r = mask.rect;
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_LAYERED,
            CLASS,
            PCWSTR::null(),
            WS_CHILD,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            Some(parent),
            None,
            Some(instance),
            None,
        )
        .ok()?;
        let owned = Cover(hwnd);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, mask.color.0 as isize);

        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA).ok()?;
        SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        )
        .ok()?;
        Some(owned)
    }
}
struct Watch {
    _stop: mpsc::Sender<()>,
    updates: mpsc::Receiver<Vec<Mask>>,
}
pub struct TrayController {
    ctx: eframe::egui::Context,
    watch: Option<Watch>,
    covers: Vec<Cover>,
}
impl TrayController {
    pub fn new(ctx: eframe::egui::Context) -> Self {
        Self {
            ctx,
            watch: None,
            covers: Vec::new(),
        }
    }
    pub fn set_hidden(&mut self, hide: bool) -> Result<(), String> {
        if !hide {
            self.restore();
        } else if self.watch.is_none() {
            let (stop, rx) = mpsc::channel();
            let (tx, updates) = mpsc::channel();
            let ctx = self.ctx.clone();
            std::thread::Builder::new()
                .name("traypop-controls".into())
                .spawn(move || monitor(ctx, rx, tx))
                .map_err(|e| e.to_string())?;
            self.watch = Some(Watch {
                _stop: stop,
                updates,
            });
        }
        Ok(())
    }
    pub fn update(&mut self) {
        if let Some(watch) = &self.watch
            && let Some(masks) = watch.updates.try_iter().last()
        {
            self.covers = masks.iter().filter_map(cover).collect();
        }
    }
    pub fn restore(&mut self) {
        self.watch = None;
        self.covers.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_english_and_spanish_glyphs() {
        for name in [
            "Red Red 3",
            "Network Ethernet",
            "Volume 50%",
            "Volumen Altavoces",
            "Clock 1:00",
            "Reloj 1:00",
        ] {
            assert!(target("SystemTray.OmniButton", name));
        }
    }
    #[test]
    fn preserves_other_buttons() {
        assert!(target("SystemTray.AccentButton", "Red Ethernet"));
        assert!(target("SystemTray.OmniButtonRight", "Volume 55%"));
        assert!(target("SystemTray.OmniButton", "Reloj 12:00"));
        assert!(!target("SystemTray.NormalButton", "Volume Mixer"));
        assert!(!target("SystemTray.OmniButton", "Battery"));
        assert!(!target("SystemTray.ShowDesktopButton", "Clock"));
        assert!(!target("SystemTray.AccentButton", "Reddit"));
    }
    #[test]
    fn rejects_whole_taskbar_and_outside_rects() {
        let bar = RECT {
            left: -1920,
            top: 1032,
            right: 0,
            bottom: 1080,
        };
        assert!(local_rect(bar, bar).is_none());
        assert!(
            local_rect(
                bar,
                RECT {
                    left: -40,
                    right: 1,
                    ..bar
                }
            )
            .is_none()
        );
        assert_eq!(
            local_rect(bar, RECT { left: -40, ..bar }).unwrap().left,
            1880
        );
    }
}
