//! Contratos de datos compartidos entre backend y UI.
//!
//! La UI depende de estos tipos, nunca de los módulos de plataforma.

/// Estado inmutable que el backend de audio publica para la capa de presentación.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSnapshot {
    pub available: bool,
    /// Volumen maestro escalar 0.0..=1.0.
    pub volume: f32,
    pub muted: bool,
    pub default_output_id: String,
    pub default_output_name: String,
    pub default_input_id: String,
    pub default_input_name: String,
    pub outputs: Vec<AudioDevice>,
    pub inputs: Vec<AudioDevice>,
    pub sessions: Vec<AudioSession>,
    /// Último aviso del worker (p. ej. error al cambiar de dispositivo).
    pub notice: Option<String>,
}

impl Default for AudioSnapshot {
    fn default() -> Self {
        Self {
            available: false,
            volume: 0.0,
            muted: false,
            default_output_id: String::new(),
            default_output_name: String::new(),
            default_input_id: String::new(),
            default_input_name: String::new(),
            outputs: Vec::new(),
            inputs: Vec::new(),
            sessions: Vec::new(),
            notice: None,
        }
    }
}

impl AudioSnapshot {
    /// Volumen efectivo para la barra visual (0 si está silenciado).
    pub fn audible_volume(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFlow {
    Render,
    Capture,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSession {
    /// Identificador de instancia de sesión (estable mientras viva la sesión).
    pub id: String,
    pub name: String,
    pub process_name: String,
    pub volume: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkKind {
    Ethernet,
    Wifi,
    #[default]
    Other,
}

impl NetworkKind {
    pub fn label(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Ethernet => "Ethernet",
            Self::Wifi => "Wi-Fi",
            Self::Other => crate::i18n::tr(lang, "Red", "Other"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkAdapter {
    pub if_index: u32,
    pub name: String,
    pub description: String,
    pub kind: NetworkKind,
    pub ipv4: Option<String>,
    pub gateway: Option<String>,
    pub signal: Option<u8>,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub link_speed_mbps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkSnapshot {
    pub available: bool,
    pub primary_kind: NetworkKind,
    pub primary_signal: Option<u8>,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub adapters: Vec<NetworkAdapter>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_mb: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TelemetrySnapshot {
    pub available: bool,
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpu_percent: Option<f32>,
    pub vram_used_gb: Option<f32>,
    pub processes: Vec<ProcessInfo>,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaSnapshot {
    pub available: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_play_pause: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audible_volume_respects_mute() {
        let snapshot = AudioSnapshot {
            available: true,
            volume: 0.4,
            muted: true,
            ..AudioSnapshot::default()
        };
        assert_eq!(snapshot.audible_volume(), 0.0);
        let snapshot = AudioSnapshot {
            muted: false,
            ..snapshot
        };
        assert_eq!(snapshot.audible_volume(), 0.4);
    }
}
