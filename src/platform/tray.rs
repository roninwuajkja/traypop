//! Native taskbar visibility, recovery for earlier releases and console shutdown.
use std::{
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicIsize, Ordering},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Graphics::Gdi::SetWindowRgn,
        System::Console::{
            CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT,
            CTRL_SHUTDOWN_EVENT, SetConsoleCtrlHandler,
        },
        UI::{
            Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage},
            WindowsAndMessaging::{
                FindWindowExW, GetPropW, PostMessageW, RemovePropW, SW_SHOW, SetPropW, ShowWindow,
                WM_CLOSE,
            },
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

/// Keep the taskbar visible for one app session.
/// The property survives a forced termination while Explorer is still running.
#[must_use]
pub struct TaskbarVisibility {
    restore_auto_hide: bool,
}

const AUTO_HIDE_MARKER: PCWSTR = w!("traypop.restore_auto_hide.v1");

fn taskbar_data() -> Option<APPBARDATA> {
    // SAFETY: Explorer owns this HWND. It is queried again on exit in case it restarted.
    let hwnd = unsafe { FindWindowExW(None, None, w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()?;
    Some(APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        ..Default::default()
    })
}

fn auto_hide_state(state: u32, enabled: bool) -> u32 {
    if enabled {
        state | ABS_AUTOHIDE
    } else {
        state & !ABS_AUTOHIDE
    }
}

impl TaskbarVisibility {
    pub fn acquire() -> Option<Self> {
        let mut data = taskbar_data()?;
        // SAFETY: SHAppBarMessage only borrows the initialized structure for the call.
        unsafe {
            let state = SHAppBarMessage(ABM_GETSTATE, &mut data) as u32;
            let marked = !GetPropW(data.hWnd, AUTO_HIDE_MARKER).0.is_null();
            let restore_auto_hide = marked || state & ABS_AUTOHIDE != 0;
            if state & ABS_AUTOHIDE != 0 {
                if !marked {
                    SetPropW(
                        data.hWnd,
                        AUTO_HIDE_MARKER,
                        Some(windows::Win32::Foundation::HANDLE(
                            std::ptr::dangling_mut::<c_void>(),
                        )),
                    )
                    .ok()?;
                }
                data.lParam = LPARAM(auto_hide_state(state, false) as isize);
                SHAppBarMessage(ABM_SETSTATE, &mut data);
            }
            Some(Self { restore_auto_hide })
        }
    }
}

impl Drop for TaskbarVisibility {
    fn drop(&mut self) {
        if !self.restore_auto_hide {
            return;
        }
        let Some(mut data) = taskbar_data() else {
            return;
        };
        // Preserve unrelated flags and avoid writing if the user already re-enabled auto-hide.
        unsafe {
            let state = SHAppBarMessage(ABM_GETSTATE, &mut data) as u32;
            if state & ABS_AUTOHIDE == 0 {
                data.lParam = LPARAM(auto_hide_state(state, true) as isize);
                SHAppBarMessage(ABM_SETSTATE, &mut data);
            }
            if SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE != 0 {
                let _ = RemovePropW(data.hWnd, AUTO_HIDE_MARKER);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_hide_preserves_other_taskbar_flags() {
        for state in [0, 1, 2, 3, 0x81] {
            let visible = auto_hide_state(state, false);
            assert_eq!(visible & ABS_AUTOHIDE, 0);
            assert_eq!(auto_hide_state(visible, state & ABS_AUTOHIDE != 0), state);
        }
    }
}
