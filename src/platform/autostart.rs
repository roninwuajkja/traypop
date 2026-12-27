//! Opción "iniciar con Windows": valor `traypop` en `HKCU\...\CurrentVersion\Run`.

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SAM_FLAGS, REG_SZ, RegCloseKey,
    RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::PCWSTR;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "traypop";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open_run_key(sam: REG_SAM_FLAGS) -> Result<HKEY, String> {
    let subkey = wide(RUN_KEY);
    let mut key = HKEY::default();
    // SAFETY: `subkey` vive durante la llamada y `key` es un local válido.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            sam,
            &mut key,
        )
    };
    status.ok().map_err(|e| format!("RegOpenKeyExW: {e}"))?;
    Ok(key)
}

fn read_command() -> Option<String> {
    let key = open_run_key(KEY_QUERY_VALUE).ok()?;
    let name = wide(VALUE_NAME);
    let mut kind = REG_SZ;
    let mut size = 0u32;
    // SAFETY: `name` vive durante la llamada; se consulta primero el tamaño.
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if status.ok().is_err() || kind != REG_SZ || size == 0 {
        // SAFETY: `key` se abrió correctamente.
        unsafe {
            let _ = RegCloseKey(key);
        }
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    // SAFETY: `buffer` tiene el tamaño indicado por la primera consulta.
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(buffer.as_mut_ptr()),
            Some(&mut size),
        )
    };
    // SAFETY: `key` se abrió correctamente.
    unsafe {
        let _ = RegCloseKey(key);
    }
    if status.ok().is_err() {
        return None;
    }
    let words: Vec<u16> = buffer
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let len = words.iter().position(|w| *w == 0).unwrap_or(words.len());
    String::from_utf16(&words[..len]).ok()
}

fn matches_current_exe(command: &str) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let path = exe.to_string_lossy();
    let quoted = format!("\"{path}\"");
    command.eq_ignore_ascii_case(&quoted) || command.eq_ignore_ascii_case(&path)
}

/// `true` si `HKCU\...\Run\traypop` existe y apunta al ejecutable actual.
pub fn is_enabled() -> bool {
    read_command().is_some_and(|command| matches_current_exe(&command))
}

/// Activa o desactiva el inicio automático con Windows para el ejecutable actual.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
        let command = format!("\"{}\"", exe.display());
        let key = open_run_key(KEY_SET_VALUE)?;
        let name = wide(VALUE_NAME);
        let data = wide(&command);
        // SAFETY: `data` es UTF-16 terminado en NUL y vive durante la llamada.
        let bytes =
            unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len() * 2) };
        // SAFETY: `key`, `name` y `bytes` son válidos durante la llamada.
        let status =
            unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes)) };
        // SAFETY: `key` se abrió correctamente.
        unsafe {
            let _ = RegCloseKey(key);
        }
        status.ok().map_err(|e| format!("RegSetValueExW: {e}"))
    } else {
        let key = open_run_key(KEY_SET_VALUE)?;
        let name = wide(VALUE_NAME);
        // SAFETY: `key` y `name` son válidos durante la llamada.
        let status = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
        // SAFETY: `key` se abrió correctamente.
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            status.ok().map_err(|e| format!("RegDeleteValueW: {e}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_value_matches_only_the_current_executable() {
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("\"{}\"", exe.display());
        assert!(matches_current_exe(&quoted));
        assert!(matches_current_exe(&exe.to_string_lossy()));
        assert!(matches_current_exe(&quoted.to_uppercase()));
        assert!(!matches_current_exe("\"C:\\otra\\ruta\\traypop.exe\""));
        assert!(!matches_current_exe(""));
    }
}
