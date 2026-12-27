#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod config_watcher;
mod i18n;
mod platform;
mod state;
mod ui;

use std::path::PathBuf;
use std::process::ExitCode;

use eframe::egui::{self, ViewportBuilder, WindowLevel, pos2, vec2};

use crate::app::TraypopApp;
use crate::platform::{tray, win32};

const APP_NAME: &str = "traypop";
/// Icono de la ventana (64×64 RGBA crudo, generado desde `assets/icon.png`).
const ICON_RGBA: &[u8] = include_bytes!("../assets/icon-64.rgba");

fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    }
}

enum Cli {
    Run { config: Option<PathBuf> },
    Help,
    Version,
}

fn main() -> ExitCode {
    match parse_cli() {
        Ok(Cli::Help) => {
            print_help();
            ExitCode::SUCCESS
        }
        Ok(Cli::Version) => {
            println!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Cli::Run { config }) => run(config),
        Err(err) => {
            show_error(&format!("{err}\n\nUsa --help para ver las opciones."));
            ExitCode::from(2)
        }
    }
}

struct Instance(windows::Win32::Foundation::HANDLE);

impl Instance {
    fn acquire() -> windows::core::Result<Option<Self>> {
        use windows::Win32::{
            Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
            System::Threading::CreateMutexW,
        };
        // A named object is created atomically. Keep the handle until the event loop exits.
        unsafe {
            let mutex = Self(CreateMutexW(
                None,
                false,
                #[cfg(test)]
                windows::core::w!("Local\\traypop.instance.test.7B2E4C9A"),
                #[cfg(not(test))]
                windows::core::w!("Local\\traypop.instance.7B2E4C9A"),
            )?);
            Ok((GetLastError() != ERROR_ALREADY_EXISTS).then_some(mutex))
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[test]
fn second_launch_is_blocked_until_the_first_exits() {
    let first = Instance::acquire().unwrap().unwrap();
    for _ in 0..3 {
        assert!(Instance::acquire().unwrap().is_none());
    }
    drop(first);
    assert!(Instance::acquire().unwrap().is_some());
}

fn run(config_arg: Option<PathBuf>) -> ExitCode {
    let _instance = match Instance::acquire() {
        Ok(Some(guard)) => guard,
        Ok(None) => return ExitCode::SUCCESS,
        Err(err) => {
            show_error(&format!("traypop: {err}"));
            return ExitCode::FAILURE;
        }
    };
    // DPI awareness por monitor antes de crear cualquier ventana o consultar el monitor.
    // Si winit ya la fijó, el error es inofensivo.
    // SAFETY: llamada de configuración de proceso sin punteros.
    let _ = unsafe {
        windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
    };

    let raw_path = config_arg.unwrap_or_else(config::default_config_path);
    let config_path = std::path::absolute(&raw_path).unwrap_or(raw_path);
    let initial = config::load_or_create(&config_path);
    if initial.created {
        eprintln!(
            "{APP_NAME}: configuración creada en {}",
            config_path.display()
        );
    }
    if let Some(err) = &initial.error {
        eprintln!("{APP_NAME}: configuración: {err}");
    }

    tray::clear_stale_hide();

    tray::install_console_handler();

    let window_cfg = &initial.config.window;
    let start_visible = !initial.config.hotzones.enabled;
    let mut viewport = ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id("traypop")
        .with_visible(start_visible)
        .with_inner_size(vec2(window_cfg.width, window_cfg.height))
        .with_icon(window_icon())
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_taskbar(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_active(false)
        .with_minimize_button(false)
        .with_maximize_button(false)
        .with_close_button(false)
        .with_drag_and_drop(false);

    if let Some((x, y)) = win32::initial_logical_position(window_cfg) {
        viewport = viewport.with_position(pos2(x, y));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        centered: false,
        persist_window: false,
        system_font_fallback: false, // Segoe UI se carga directamente; ahorra RAM y CPU
        dithering: false,
        clipboard_shortcuts: false,
        ..Default::default()
    };

    let creator_path = config_path.clone();
    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            let app = TraypopApp::new(cc, creator_path, initial).map_err(|msg| {
                Box::new(std::io::Error::other(msg)) as Box<dyn std::error::Error + Send + Sync>
            })?;
            Ok(Box::new(app))
        }),
    );

    // Cinturón y tirantes: aunque on_exit/Drop ya restauran, nos aseguramos tras el event loop.

    tray::clear_app_window();
    tray::uninstall_console_handler();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            show_error(&format!("No se pudo iniciar la interfaz: {err}"));
            ExitCode::FAILURE
        }
    }
}

fn parse_cli() -> Result<Cli, String> {
    let mut args = std::env::args_os().skip(1);
    let mut config = None;

    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        match text.as_ref() {
            "-h" | "--help" => return Ok(Cli::Help),
            "-V" | "--version" => return Ok(Cli::Version),
            "-c" | "--config" => {
                let value = args
                    .next()
                    .ok_or_else(|| "falta la ruta después de --config".to_owned())?;
                config = Some(PathBuf::from(value));
            }
            other => return Err(format!("argumento no reconocido: {other}")),
        }
    }

    Ok(Cli::Run { config })
}

fn print_help() {
    println!(
        "{APP_NAME} {} — slide-out panel for the edges of Windows 11: network, performance,\n\
         audio, clock, media and profiles; optional classic bar mode (hotzones.enabled = false)\n\
         and Only traypop mode (hides the network, volume and clock controls while keeping Start and apps)\n\n\
         USAGE:\n    traypop [OPTIONS]\n\n\
         OPTIONS:\n    -c, --config <path>   TOML config file (default %APPDATA%\\traypop\\config.toml)\n    \
         -h, --help            Show this help and exit\n    \
         -V, --version         Show the version and exit\n\n\
         USING IT:\n    \
         Hot zones                 Move the mouse to the top, left or right screen edge; the\n    \
                                   panel opens next to that edge and closes when you leave\n    \
         Pin button in the header  Keep the panel open even when the mouse leaves\n    \
         Double-click a box        Open its detail screen (rates, metrics, audio, clock, media)\n    \
         Sliders button in header  Settings: language, Start with Windows, system tray mode,\n    \
                                   hot zones, animation, box order\n    \
         Mouse wheel over volume   Volume ±2% per notch\n    \
         Middle click on volume    Toggle mute\n    \
         Right click               Menu: reload config, configure panel, open config.toml, quit\n    \
         Mouse wheel inside panel  Scroll the boxes when they do not fit\n\n\
         Settings live in the config file (hot reload), in the in-app Settings screen\n\
         and in Windows' display language (Spanish/English).",
        env!("CARGO_PKG_VERSION")
    );
}

fn show_error(message: &str) {
    eprintln!("{APP_NAME}: {message}");

    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::PCWSTR;

    let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    let caption: Vec<u16> = APP_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: ambos buffers terminan en NUL y viven durante toda la llamada.
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}
