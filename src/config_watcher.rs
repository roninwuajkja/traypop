//! Observa el directorio de configuración con `notify` y despierta a egui.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

pub struct ConfigWatcher {
    /// Mantiene vivo el watcher mientras viva la app.
    _watcher: RecommendedWatcher,
    pub events: Receiver<()>,
}

/// Vigila el directorio padre (no el archivo) para sobrevivir a guardados atómicos
/// (escribir temporal + rename), habituales en VS Code, Notepad++, etc.
pub fn watch(path: &Path, ctx: eframe::egui::Context) -> Result<ConfigWatcher, String> {
    let parent: PathBuf = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let target_name = path.file_name().map(|n| n.to_os_string());

    let (tx, rx) = channel::<()>();

    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        let Ok(event) = result else {
            return;
        };
        let relevant = match &target_name {
            Some(name) => {
                event.paths.is_empty()
                    || event
                        .paths
                        .iter()
                        .any(|event_path| event_path.file_name() == Some(name.as_os_str()))
            }
            None => true,
        };
        if relevant && tx.send(()).is_ok() {
            ctx.request_repaint();
        }
    })
    .map_err(|e| format!("no se pudo crear el watcher: {e}"))?;

    watcher
        .watch(&parent, RecursiveMode::NonRecursive)
        .map_err(|e| format!("no se pudo vigilar {}: {e}", parent.display()))?;

    Ok(ConfigWatcher {
        _watcher: watcher,
        events: rx,
    })
}
