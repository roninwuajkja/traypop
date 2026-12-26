//! Detección de aplicaciones en pantalla completa (modo juego).

use std::mem::size_of;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsZoomed,
};

/// `true` si la ventana en primer plano pertenece a otra app, no está maximizada ni
/// minimizada y cubre por completo el monitor donde reside (juego o vídeo a pantalla completa).
pub fn is_fullscreen_app_foreground() -> bool {
    // SAFETY: consultas Win32 sin punteros persistentes.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return false;
        }
        if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
            // Una ventana maximizada normal (navegador, explorador…) no es pantalla completa.
            return false;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == GetCurrentProcessId() || pid == 0 {
            return false;
        }

        let mut class_buffer = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class_buffer);
        if len > 0 {
            let class = String::from_utf16_lossy(&class_buffer[..len as usize]);
            if matches!(
                class.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
            ) {
                return false;
            }
        }

        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let monitor_rect = info.rcMonitor;
        let tolerance = 2; // píxeles para bordes de frameless fullscreen
        rect.left <= monitor_rect.left + tolerance
            && rect.top <= monitor_rect.top + tolerance
            && rect.right >= monitor_rect.right - tolerance
            && rect.bottom >= monitor_rect.bottom - tolerance
    }
}
