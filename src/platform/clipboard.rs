//! Utilidades de portapapeles Win32 (sin dependencias adicionales).

use std::mem::size_of;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;

/// Copia `text` al portapapeles como texto Unicode.
pub fn copy_text(text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * size_of::<u16>();

    // SAFETY: buffers y handles propios; el portapapeles se cierra siempre al final.
    unsafe {
        let hglobal = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|e| e.to_string())?;
        let dst = GlobalLock(hglobal);
        if dst.is_null() {
            let _ = GlobalFree(Some(hglobal));
            return Err("GlobalLock falló".to_owned());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst.cast::<u16>(), wide.len());
        let _ = GlobalUnlock(hglobal);

        if let Err(err) = OpenClipboard(None) {
            let _ = GlobalFree(Some(hglobal));
            return Err(format!("OpenClipboard: {err}"));
        }

        let result = (|| -> Result<(), String> {
            EmptyClipboard().map_err(|e| format!("EmptyClipboard: {e}"))?;
            // Tras SetClipboardData con éxito, el sistema es dueño de la memoria.
            SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hglobal.0)))
                .map(|_| ())
                .map_err(|e| format!("SetClipboardData: {e}"))
        })();

        let _ = CloseClipboard();
        if result.is_err() {
            let _ = GlobalFree(Some(HGLOBAL(hglobal.0)));
        }
        result
    }
}
