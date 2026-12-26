//! Backend multimedia: Windows Media Session (SMTC) en un hilo propio.

use std::future::IntoFuture;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::task::{Context, Poll, Waker};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use windows::Foundation::IAsyncOperation;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};

use crate::state::MediaSnapshot;

#[derive(Debug, Clone, Copy)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    Refresh,
    SetPollInterval(Duration),
    Shutdown,
}

pub struct MediaService {
    commands: Sender<MediaCommand>,
    snapshots: Receiver<MediaSnapshot>,
    thread: Option<JoinHandle<()>>,
}

impl MediaService {
    pub fn spawn(ctx: egui::Context, poll_interval: Duration, paused: Arc<AtomicBool>) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("traypop-media".to_owned())
            .spawn(move || media_worker(ctx, command_rx, snapshot_tx, poll_interval, paused))
            .ok();
        Self {
            commands: command_tx,
            snapshots: snapshot_rx,
            thread,
        }
    }

    pub fn send(&self, command: MediaCommand) {
        let _ = self.commands.send(command);
    }

    pub fn latest_snapshot(&self) -> Option<MediaSnapshot> {
        let mut latest = None;
        while let Ok(snapshot) = self.snapshots.try_recv() {
            latest = Some(snapshot);
        }
        latest
    }
}

impl Drop for MediaService {
    fn drop(&mut self) {
        let _ = self.commands.send(MediaCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn media_worker(
    ctx: egui::Context,
    commands: Receiver<MediaCommand>,
    snapshots: Sender<MediaSnapshot>,
    mut poll_interval: Duration,
    paused: Arc<AtomicBool>,
) {
    // WinRT requiere un apartamento COM inicializado en este hilo.
    let _ = windows::core::init_mta();
    let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
    let mut last_published: Option<MediaSnapshot> = None;
    let mut last_poll = Instant::now() - Duration::from_secs(60);

    loop {
        if paused.load(Ordering::Relaxed) {
            match commands.recv_timeout(Duration::from_millis(200)) {
                Ok(MediaCommand::Shutdown) => break,
                Ok(MediaCommand::SetPollInterval(interval)) => {
                    poll_interval = interval;
                    continue;
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        let timeout = poll_interval.saturating_sub(last_poll.elapsed());
        let mut force = false;
        let mut exit = false;
        match commands.recv_timeout(timeout) {
            Ok(cmd) => {
                apply_media_command(cmd, &mut poll_interval, &mut manager, &mut force, &mut exit);
                while !exit {
                    match commands.try_recv() {
                        Ok(cmd) => apply_media_command(
                            cmd,
                            &mut poll_interval,
                            &mut manager,
                            &mut force,
                            &mut exit,
                        ),
                        Err(_) => break,
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if exit {
            break;
        }

        if force || last_poll.elapsed() >= poll_interval {
            if manager.is_none() {
                manager = request_manager();
            }
            let snapshot = manager.as_ref().map(read_snapshot).unwrap_or_default();
            if last_published.as_ref() != Some(&snapshot) {
                last_published = Some(snapshot.clone());
                if snapshots.send(snapshot).is_ok() {
                    ctx.request_repaint();
                }
            }
            last_poll = Instant::now();
        }
    }
}

fn apply_media_command(
    command: MediaCommand,
    poll_interval: &mut Duration,
    manager: &mut Option<GlobalSystemMediaTransportControlsSessionManager>,
    force: &mut bool,
    exit: &mut bool,
) {
    match command {
        MediaCommand::Shutdown => *exit = true,
        MediaCommand::SetPollInterval(interval) => *poll_interval = interval,
        MediaCommand::Refresh => *force = true,
        MediaCommand::PlayPause | MediaCommand::Next | MediaCommand::Previous => {
            if manager.is_none() {
                *manager = request_manager();
            }
            if let Some(manager) = manager.as_ref()
                && let Ok(session) = manager.GetCurrentSession()
            {
                let _ = match command {
                    MediaCommand::PlayPause => run_async(session.TryTogglePlayPauseAsync()),
                    MediaCommand::Next => run_async(session.TrySkipNextAsync()),
                    MediaCommand::Previous => run_async(session.TrySkipPreviousAsync()),
                    _ => Ok(false),
                };
            }
            *force = true;
        }
    }
}

fn request_manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    let operation = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?;
    block_on(operation).ok()
}

fn read_snapshot(manager: &GlobalSystemMediaTransportControlsSessionManager) -> MediaSnapshot {
    let Ok(session) = manager.GetCurrentSession() else {
        return MediaSnapshot::default();
    };
    let Ok(info) = session.GetPlaybackInfo() else {
        return MediaSnapshot::default();
    };
    let status = info.PlaybackStatus().unwrap_or(PlaybackStatus::Closed);
    let relevant = matches!(
        status,
        PlaybackStatus::Playing
            | PlaybackStatus::Paused
            | PlaybackStatus::Opened
            | PlaybackStatus::Changing
    );
    if !relevant {
        return MediaSnapshot::default();
    }
    let playing = status == PlaybackStatus::Playing;
    let controls = info.Controls().ok();
    let (can_next, can_previous, can_play_pause) = match controls.as_ref() {
        Some(controls) => (
            controls.IsNextEnabled().unwrap_or(false),
            controls.IsPreviousEnabled().unwrap_or(false),
            controls.IsPlayPauseToggleEnabled().unwrap_or(false),
        ),
        None => (true, true, true),
    };

    let mut title = String::new();
    let mut artist = String::new();
    let mut album = String::new();
    if let Ok(operation) = session.TryGetMediaPropertiesAsync()
        && let Ok(properties) = block_on(operation)
    {
        title = properties
            .Title()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        artist = properties
            .Artist()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        if artist.trim().is_empty() {
            artist = properties
                .AlbumArtist()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
        }
        if artist.trim().is_empty() {
            artist = properties
                .Subtitle()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
        }
        album = properties
            .AlbumTitle()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
    }
    if title.trim().is_empty() {
        title = "Reproduciendo".to_owned();
    }
    let source_app = session
        .SourceAppUserModelId()
        .map(|s| friendly_source(&s.to_string_lossy()))
        .unwrap_or_default();

    MediaSnapshot {
        available: true,
        playing,
        title: title.trim().to_owned(),
        artist: artist.trim().to_owned(),
        album: album.trim().to_owned(),
        source_app,
        can_next,
        can_previous,
        can_play_pause,
    }
}

fn friendly_source(raw: &str) -> String {
    let tail = raw.rsplit('\\').next().unwrap_or(raw);
    let tail = tail.split('!').next().unwrap_or(tail);
    tail.trim_end_matches(".exe").to_owned()
}

/// Ejecuta una acción SMTC (`TryPlayAsync`, etc.) que devuelve `IAsyncOperation<bool>`.
fn run_async(
    operation: windows::core::Result<IAsyncOperation<bool>>,
) -> windows::core::Result<bool> {
    block_on(operation?)
}

/// Ejecutor mínimo de un futuro WinRT: sondea cada 1 ms hasta completar.
/// Se usa sólo en el hilo de medios, nunca en el hilo de UI.
fn block_on<F>(future: F) -> F::Output
where
    F: IntoFuture,
{
    let mut context = Context::from_waker(Waker::noop());
    let mut future = std::pin::pin!(future.into_future());
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::sleep(Duration::from_millis(1)),
        }
    }
}
