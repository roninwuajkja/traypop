//! Frontera entre la app y el sistema operativo.

pub mod audio;
pub mod autostart;
pub mod clipboard;
pub mod display;
pub mod foreground;
pub mod hotzones;
pub mod locale;
pub mod media;
pub mod network;
pub mod process;
pub mod telemetry;
pub mod tray;
pub mod win32;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, RecvTimeoutError},
};
use std::time::Duration;

/// A refresh command wakes each idle worker when the panel opens.
/// Shutdown and configuration commands must still be handled while idle.
fn wait_command<T>(
    commands: &Receiver<T>,
    paused: &AtomicBool,
    timeout: Duration,
) -> Result<T, RecvTimeoutError> {
    if paused.load(Ordering::Acquire) {
        commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
    } else {
        commands.recv_timeout(timeout)
    }
}

#[test]
fn idle_workers_wait_for_commands_instead_of_polling() {
    use std::sync::mpsc;
    let (tx, rx) = mpsc::channel();
    let idle = AtomicBool::new(true);
    let sender = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(5));
        tx.send(42).unwrap();
    });
    assert_eq!(wait_command(&rx, &idle, Duration::ZERO), Ok(42));
    sender.join().unwrap();
    assert_eq!(
        wait_command(&rx, &idle, Duration::ZERO),
        Err(RecvTimeoutError::Disconnected)
    );
}
