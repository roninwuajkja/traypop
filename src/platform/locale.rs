//! Idioma de pantalla de Windows (`GetUserDefaultUILanguage`) para `language = "auto"`.

use std::sync::OnceLock;

use crate::i18n::Lang;

/// Idioma de la interfaz configurado en Windows: español si el idioma principal
/// es español; inglés para cualquier otro.
pub fn system_language() -> Lang {
    // SAFETY: consulta de configuración regional sin punteros ni estado propio.
    let lang_id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    match lang_id & 0x3FF {
        0x0A => Lang::Es, // LANG_SPANISH
        _ => Lang::En,
    }
}

/// Resultado de `system_language` cacheado (no cambia durante la sesión).
pub fn cached_system_language() -> Lang {
    static CACHE: OnceLock<Lang> = OnceLock::new();
    *CACHE.get_or_init(system_language)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_language_maps_to_supported_languages() {
        assert!(matches!(system_language(), Lang::Es | Lang::En));
    }
}
