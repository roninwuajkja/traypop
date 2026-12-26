//! Modos de pantalla: consulta y cambio de la tasa de refresco (perfiles).

use std::mem::size_of;

use windows::Win32::Graphics::Gdi::{
    CDS_TEST, CDS_UPDATEREGISTRY, ChangeDisplaySettingsExW, DEVMODEW, DISP_CHANGE,
    DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH,
    ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
};
use windows::core::PCWSTR;

fn display_name(disp: DISP_CHANGE) -> &'static str {
    match disp.0 {
        0 => "cambio correcto",
        1 => "es necesario reiniciar",
        -1 => "modo fallido",
        -2 => "modo no válido",
        -3 => "modo no recomendado",
        -4 => "modo no admitido por el controlador",
        -5 => "error de asignación de memoria",
        -6 => "sin controlador de pantalla",
        _ => "error desconocido",
    }
}

fn current_mode() -> Result<DEVMODEW, String> {
    let mut devmode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: estructura inicializada con su tamaño; EnumDisplaySettingsW escribe en ella.
    let ok = unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut devmode) };
    if ok.as_bool() {
        Ok(devmode)
    } else {
        Err("EnumDisplaySettingsW no devolvió el modo actual".to_owned())
    }
}

/// Tasa de refresco actual del monitor primario, en Hz.
pub fn current_refresh_rate() -> Option<u32> {
    current_mode().ok().map(|dm| dm.dmDisplayFrequency)
}

/// Aplica `hz` al monitor primario tras validarlo con `CDS_TEST`. Devuelve la tasa aplicada.
pub fn set_refresh_rate(hz: u32) -> Result<u32, String> {
    if hz == 0 {
        return Ok(current_refresh_rate().unwrap_or(0));
    }
    let mut devmode = current_mode()?;
    if devmode.dmDisplayFrequency == hz {
        return Ok(hz);
    }

    devmode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
    devmode.dmDisplayFrequency = hz;

    // SAFETY: `devmode` es una estructura válida y viva durante ambas llamadas.
    unsafe {
        let test = ChangeDisplaySettingsExW(PCWSTR::null(), Some(&devmode), None, CDS_TEST, None);
        if test != DISP_CHANGE_SUCCESSFUL {
            return Err(format!(
                "{hz} Hz no es válido para el modo actual: {} ({})",
                display_name(test),
                test.0
            ));
        }
        let applied = ChangeDisplaySettingsExW(
            PCWSTR::null(),
            Some(&devmode),
            None,
            CDS_UPDATEREGISTRY,
            None,
        );
        if applied != DISP_CHANGE_SUCCESSFUL {
            return Err(format!(
                "no se pudo aplicar {hz} Hz: {} ({})",
                display_name(applied),
                applied.0
            ));
        }
    }
    Ok(hz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_query_current_mode() {
        // En una sesión Windows normal siempre hay un modo primario; el test no cambia nada.
        if let Some(hz) = current_refresh_rate() {
            assert!(hz > 0);
        }
    }
}
