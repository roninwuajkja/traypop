//! Idioma de la interfaz: español e inglés.
//!
//! El idioma activo se resuelve en `app.rs` a partir de `[ui] language`
//! (`auto` sigue el idioma de pantalla de Windows; `es`/`en` lo fuerzan).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    /// Nombre del idioma en el propio idioma (para selectores).
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
        }
    }
}

/// Devuelve el texto en español o inglés según el idioma activo.
#[inline]
pub const fn tr(lang: Lang, es: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Es => es,
        Lang::En => en,
    }
}
