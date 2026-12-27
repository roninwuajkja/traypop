//! Zonas sensibles ("hot zones") en los bordes del escritorio.
//!
//! Un hilo ligero sondea la posición del ratón (25 ms) y emite un evento sólo en la
//! transición de fuera→dentro de alguna zona. No crea ventanas ni intercepta clics.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::config::HotZone;
use crate::platform::win32;

const POLL_INTERVAL: Duration = Duration::from_millis(25);
const RECTS_REFRESH: Duration = Duration::from_secs(1);

#[derive(Debug, Clone)]
pub enum HotZoneCommand {
    Configure {
        enabled: bool,
        zones: Vec<HotZone>,
        thickness: f32,
    },
    Shutdown,
}

pub struct HotZoneService {
    commands: Sender<HotZoneCommand>,
    events: Receiver<HotZone>,
    thread: Option<JoinHandle<()>>,
}

impl HotZoneService {
    pub fn spawn(
        ctx: egui::Context,
        enabled: bool,
        zones: Vec<HotZone>,
        thickness: f32,
        paused: Arc<AtomicBool>,
    ) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("traypop-hotzones".to_owned())
            .spawn(move || {
                hotzone_worker(ctx, command_rx, event_tx, enabled, zones, thickness, paused)
            })
            .ok();
        Self {
            commands: command_tx,
            events: event_rx,
            thread,
        }
    }

    pub fn configure(&self, enabled: bool, zones: Vec<HotZone>, thickness: f32) {
        let _ = self.commands.send(HotZoneCommand::Configure {
            enabled,
            zones,
            thickness,
        });
    }

    pub fn latest_event(&self) -> Option<HotZone> {
        let mut latest = None;
        while let Ok(zone) = self.events.try_recv() {
            latest = Some(zone);
        }
        latest
    }
}

impl Drop for HotZoneService {
    fn drop(&mut self) {
        let _ = self.commands.send(HotZoneCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn hotzone_worker(
    ctx: egui::Context,
    commands: Receiver<HotZoneCommand>,
    events: Sender<HotZone>,
    mut enabled: bool,
    mut zones: Vec<HotZone>,
    mut thickness: f32,
    paused: Arc<AtomicBool>,
) {
    let mut rects = hotzone_rects(&zones, thickness);
    let mut last_refresh = Instant::now();
    let mut was_inside = false;

    loop {
        match commands.recv_timeout(if !enabled {
            Duration::from_secs(86400)
        } else if paused.load(Ordering::Acquire) {
            Duration::from_millis(200)
        } else {
            POLL_INTERVAL
        }) {
            Ok(HotZoneCommand::Shutdown) => break,
            Ok(HotZoneCommand::Configure {
                enabled: new_enabled,
                zones: new_zones,
                thickness: new_thickness,
            }) => {
                enabled = new_enabled;
                zones = new_zones;
                thickness = new_thickness;
                rects = hotzone_rects(&zones, thickness);
                last_refresh = Instant::now();
                was_inside = false;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        while let Ok(command) = commands.try_recv() {
            match command {
                HotZoneCommand::Shutdown => return,
                HotZoneCommand::Configure {
                    enabled: new_enabled,
                    zones: new_zones,
                    thickness: new_thickness,
                } => {
                    enabled = new_enabled;
                    zones = new_zones;
                    thickness = new_thickness;
                    rects = hotzone_rects(&zones, thickness);
                    last_refresh = Instant::now();
                    was_inside = false;
                }
            }
        }

        if !enabled {
            was_inside = false;
            continue;
        }
        if last_refresh.elapsed() >= RECTS_REFRESH {
            rects = hotzone_rects(&zones, thickness);
            last_refresh = Instant::now();
        }

        let inside = cursor_position().and_then(|point| {
            rects
                .iter()
                .find(|(_, rect)| point_in_rect(point, rect))
                .map(|(zone, _)| *zone)
        });

        if paused.load(Ordering::Acquire) {
            // En modo juego/pantalla completa no se disparan zonas; al salir, el ratón
            // debe salir y volver a entrar para abrir.
            was_inside = inside.is_some();
            continue;
        }

        if let Some(zone) = inside {
            if !was_inside {
                if events.send(zone).is_ok() {
                    ctx.request_repaint();
                }
                was_inside = true;
            }
        } else {
            was_inside = false;
        }
    }
}

fn cursor_position() -> Option<POINT> {
    let mut point = POINT::default();
    // SAFETY: `point` es un local válido.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some(point)
}

/// Posición actual del cursor en píxeles físicos de pantalla.
pub fn pointer_position() -> Option<POINT> {
    cursor_position()
}

fn point_in_rect(point: POINT, rect: &RECT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

/// Calcula las franjas sensibles según el croquis: mitad superior del borde superior
/// (izquierda/derecha), mitad superior e inferior de los bordes izquierdo y derecho.
pub fn hotzone_rects(zones: &[HotZone], thickness_points: f32) -> Vec<(HotZone, RECT)> {
    let Ok((work, _)) = win32::primary_work_area() else {
        return Vec::new();
    };
    // SAFETY: consulta DPI sin estado.
    let dpi = unsafe { GetDpiForSystem() };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    hotzone_rects_for(work, scale, zones, thickness_points)
}

/// Variante pura de `hotzone_rects` para pruebas y geometría ya conocida.
fn hotzone_rects_for(
    work: RECT,
    scale: f32,
    zones: &[HotZone],
    thickness_points: f32,
) -> Vec<(HotZone, RECT)> {
    let thickness = ((thickness_points * scale).round() as i32).max(1);
    let inset = (10.0 * scale).round() as i32;
    let center_gap = (14.0 * scale).round() as i32;
    let mid_x = (work.left + work.right) / 2;
    let mid_y = (work.top + work.bottom) / 2;

    let mut out = Vec::new();
    for zone in zones {
        let rect = match zone {
            HotZone::TopLeft => RECT {
                left: work.left + inset,
                right: mid_x - center_gap / 2,
                top: work.top,
                bottom: work.top + thickness,
            },
            HotZone::TopRight => RECT {
                left: mid_x + center_gap / 2,
                right: work.right - inset,
                top: work.top,
                bottom: work.top + thickness,
            },
            HotZone::LeftTop => RECT {
                left: work.left,
                right: work.left + thickness,
                top: work.top + inset,
                bottom: mid_y - center_gap / 2,
            },
            HotZone::LeftBottom => RECT {
                left: work.left,
                right: work.left + thickness,
                top: mid_y + center_gap / 2,
                bottom: work.bottom - inset,
            },
            HotZone::RightTop => RECT {
                left: work.right - thickness,
                right: work.right,
                top: work.top + inset,
                bottom: mid_y - center_gap / 2,
            },
            HotZone::RightBottom => RECT {
                left: work.right - thickness,
                right: work.right,
                top: mid_y + center_gap / 2,
                bottom: work.bottom - inset,
            },
        };
        if rect.right > rect.left && rect.bottom > rect.top {
            out.push((*zone, rect));
        }
    }
    out
}

/// `true` si el cursor está ahora mismo sobre alguna de las zonas configuradas.
pub fn cursor_in_hotzones(zones: &[HotZone], thickness_points: f32) -> bool {
    let Some(point) = cursor_position() else {
        return false;
    };
    hotzone_rects(zones, thickness_points)
        .iter()
        .any(|(_, rect)| point_in_rect(point, rect))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work_2560() -> RECT {
        RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1392,
        }
    }

    #[test]
    fn zones_follow_the_sketch_layout() {
        let rects = hotzone_rects_for(work_2560(), 1.0, &HotZone::ALL, 5.0);
        assert_eq!(rects.len(), 6);
        let find = |zone: HotZone| rects.iter().find(|(z, _)| *z == zone).unwrap().1;

        // Borde superior: dos mitades con hueco central y margen lateral de 10 px.
        assert_eq!(
            find(HotZone::TopLeft),
            RECT {
                left: 10,
                right: 1273,
                top: 0,
                bottom: 5
            }
        );
        assert_eq!(
            find(HotZone::TopRight),
            RECT {
                left: 1287,
                right: 2550,
                top: 0,
                bottom: 5
            }
        );

        // Bordes laterales: mitad superior y mitad inferior, sin tocar el borde inferior.
        assert_eq!(
            find(HotZone::LeftTop),
            RECT {
                left: 0,
                right: 5,
                top: 10,
                bottom: 689
            }
        );
        assert_eq!(
            find(HotZone::LeftBottom),
            RECT {
                left: 0,
                right: 5,
                top: 703,
                bottom: 1382
            }
        );
        assert_eq!(
            find(HotZone::RightTop),
            RECT {
                left: 2555,
                right: 2560,
                top: 10,
                bottom: 689
            }
        );
        assert_eq!(
            find(HotZone::RightBottom),
            RECT {
                left: 2555,
                right: 2560,
                top: 703,
                bottom: 1382
            }
        );
    }

    #[test]
    fn zones_respect_selected_subset_and_scale_with_dpi() {
        let rects = hotzone_rects_for(work_2560(), 2.0, &[HotZone::RightTop], 5.0);
        assert_eq!(rects.len(), 1);
        assert_eq!(
            rects[0].1,
            RECT {
                left: 2550,
                right: 2560,
                top: 20,
                bottom: 682
            }
        );
    }

    #[test]
    fn degenerate_areas_yield_no_zones() {
        let tiny = RECT {
            left: 0,
            top: 0,
            right: 12,
            bottom: 12,
        };
        assert!(hotzone_rects_for(tiny, 1.0, &HotZone::ALL, 5.0).is_empty());
        assert!(hotzone_rects_for(work_2560(), 1.0, &[], 5.0).is_empty());
    }

    #[test]
    fn point_in_rect_is_half_open() {
        let rect = RECT {
            left: 10,
            right: 20,
            top: 0,
            bottom: 5,
        };
        assert!(point_in_rect(POINT { x: 10, y: 0 }, &rect));
        assert!(point_in_rect(POINT { x: 19, y: 4 }, &rect));
        assert!(!point_in_rect(POINT { x: 20, y: 4 }, &rect));
        assert!(!point_in_rect(POINT { x: 15, y: 5 }, &rect));
    }
}
