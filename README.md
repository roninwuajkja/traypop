# traypop

<img src="assets/icon.png" width="86" align="right" alt="traypop icon">

[![Release](https://img.shields.io/github/v/release/roninwuajkja/traypop?color=4CC2FF)](https://github.com/roninwuajkja/traypop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rustyard](https://img.shields.io/badge/Rustyard-in%20review-4CC2FF)](https://github.com/rustyardorg/rustyard/pull/662)

**A slide-out panel for the edges of Windows 11**, written in Rust (edition 2024, `eframe`/egui + Win32; no Electron, WebView2 or Tauri): move the mouse to the top, left or right edge of the screen and a panel opens next to that zone with **network, performance, audio, clock, media and profiles**; move the mouse away and it closes by itself. It has built-in settings (hot zones, animation, boxes, language, start with Windows, Windows taskbar mode), **double-click detail screens** for every box, an optional **Only traypop** mode that hides the whole Windows taskbar (and its system tray) while traypop runs, and a **classic bar mode** with per-app audio mixer, calendar, process list and audio + display profiles. Everything lives in a single borderless window, with live-reloaded TOML configuration.

<p align="center">
  <img src="docs/screenshots/dashboard.png" alt="traypop main panel" width="280">
  &nbsp;
  <img src="docs/screenshots/settings.png" alt="traypop settings screen" width="280">
  &nbsp;
  <img src="docs/screenshots/card-telemetry.png" alt="Performance box detail screen" width="280">
</p>
<p align="center"><sub>Main panel, Settings and a box detail screen (double-click any box: third image shows the Performance box with metric toggles, big cards and busiest processes).</sub></p>
<p align="center"><sub>Captured with the default dark theme, opaque panel for documentation (with <code>acrylic = true</code> the background is translucent and shows Windows' acrylic). Interface available in English and Spanish; it follows the Windows display language by default.</sub></p>

> **Status:** the original brief's features (sections 1–3) plus **hot zones, animated drawer, in-app settings, pin, English/Spanish UI, start with Windows, per-box detail screens and the Only traypop taskbar mode** are implemented and tested on Windows 11 Pro (build 26200), except for the caveats listed in [Honest limitations and notes](#honest-limitations-and-notes) (e.g. GPU temperature is not read; GPU usage and VRAM are shown).

---

## Installation

**Installer (recommended):** download `traypop-<version>-windows-x86_64-setup.exe` from [Releases](https://github.com/roninwuajkja/traypop/releases/latest) and run it.

- Installs **per user** into `%LOCALAPPDATA%\Programs\traypop` (no administrator prompt), creates a Start Menu shortcut and an entry in *Apps & Features*; the wizard is available in English and Spanish (picked from your Windows display language), is branded with the traypop icon and can add an optional desktop shortcut.
- **Installer guide — where should traypop appear?** A wizard page lets you pick any of the six screen edges, the classic always-visible bar, and whether the Windows taskbar stays (*traypop + Windows taskbar*, the default) or disappears while traypop runs (*Only traypop*). The choices are saved to `%APPDATA%\traypop\config.ui.toml` (only when they differ from the default all-zones + Windows-taskbar setup), so traypop is already configured even if you do not open it after installing. Existing settings are never overwritten by upgrades and the page is skipped when a sidecar already exists; you can change everything later in Settings.
- **Silent install:** `traypop-0.3.1-windows-x86_64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART` (keeps the defaults; no guide page).
- **Portable ZIP:** `traypop-0.3.1-windows-x86_64-portable.zip` contains `traypop.exe`, `traypop.ico`, `README.md`, `LICENSE` and `config.example.toml`; unzip it and run `traypop.exe` — nothing is installed. **Rustyard installs this ZIP.**
- **Start with Windows** is a toggle in the app's **Settings → Application** (per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` entry, works for the installer and the portable ZIP; removed on uninstall).
- **Windows taskbar mode** in **Settings → Windows taskbar**: *traypop + Windows taskbar* (default) keeps both; *Only traypop* hides the whole Windows taskbar (Start, search, app buttons and the system tray with network, volume, clock/date and tray icons) while traypop runs, and restores it when traypop exits or you switch back.
- **Uninstall:** *Settings → Apps → Installed apps → traypop* (or `unins000.exe` in the install folder). Removes the program, shortcuts, the autostart entry and `%APPDATA%\traypop`.
- Every release ships the installer, the portable ZIP and a `.sha256` next to each file. Files are built and published by GitHub Actions and attested with `actions/attest-build-provenance` (`gh attestation verify <file> --repo roninwuajkja/traypop`).
- The executable is **not code-signed**, so SmartScreen may warn on first run (*More info → Run anyway*).
- **Rustyard:** listed via [rustyardorg/rustyard#662](https://github.com/rustyardorg/rustyard/pull/662); once the maintainers merge the entry it appears at `https://rustyard.store/apps/traypop/`.

Prefer building from source? See [Build and run from source](#build-and-run-from-source).

---

## Features

### Hot zones, drawer and settings (default mode)

- **Six hot zones** on the edges of the primary work area:
  - **top edge:** left half (`top_left`) and right half (`top_right`), with a 10 logical-px inset from the corners and a 14-px gap around the center;
  - **left edge:** upper half (`left_top`) and lower half (`left_bottom`);
  - **right edge:** upper half (`right_top`) and lower half (`right_bottom`);
  - the bottom edge (taskbar) has no zones.
- **Lightweight polling:** a dedicated thread calls `GetCursorPos` every 25 ms and only fires on the outside → inside transition of a zone. No windows are created, no hooks are installed, clicks are never intercepted. `open_delay_ms` (80 ms by default) prevents accidental openings from quick brushes.
- **Single drawer** inside the same eframe `HWND`, no extra windows: it anchors to the corner of the active zone (top-left, top-right, left zones → left edge, right zones → right edge) and sizes itself to its content.
- **Open/close animation** (toggle, `duration_ms`, style `slide` / `fade` / `slide_fade`, easing `linear` / `ease_out_cubic` / `ease_in_out_cubic` / `ease_out_back`). Frames are driven by the display's vsync while the animation runs (continuous repaint, no fixed 16 ms timer), the window rect is only sent to Win32 when it actually changes, and the acrylic helper follows the panel. The slide enters from the matching screen edge; the fade uses egui's global opacity. **Smooth handoff to acrylic:** with fade styles the native acrylic appears part-way through the animation (from 60 % progress) and the dark overlay fill then crossfades out smoothly over it, so there is no abrupt jump from the solid panel to the translucent acrylic look at the end of the opening (or the start of the closing).
- **Pin button** in the drawer header: keeps the panel open even when the mouse leaves. The pin state is saved in the `config.ui.toml` sidecar (`[drawer] pinned = true`), so it survives restarts. Click it again (or close with ×) to unpin/close.
- **Auto-close:** if the panel was opened by a zone, is on the main view, is not pinned and the mouse is outside the real window rect and all zones, it closes with animation after `close_delay_ms` (300 ms). Moving the mouse back during the automatic close cancels it; × always closes. The **Settings screen never auto-closes**. Once the mouse leaves, egui wakes on the pointer-leave event and a single repaint is scheduled for the end of `close_delay_ms` (a 200 ms fallback covers any missed event).
- **Info boxes** (same order and visibility as `[modules] order`):

  | Box | Content | Base height |
  |---|---|---|
  | Network | ↓/↑ speed, primary adapter, IP and gateway (hideable), **Copy IP** button | 104 |
  | Performance | CPU / RAM / GPU / VRAM with bars, per `telemetry.metrics` (editable from its detail screen) | 126 |
  | Audio | Speaker (click = mute), percentage, master slider, default output | 108 |
  | Clock & date | Time, seconds if the format asks for them, ISO week, long day and date (each toggleable from its detail screen) | 126 |
  | Media | Title, artist, album, previous / play-pause / next; hidden without an SMTC session (or while paused if `media.show_when_paused = false`) | 112 |
  | Profiles | Up to 3 profiles as chips (apply on click); **always visible** when in the order: shows a hint with `[[profiles]]` example when none are configured | 74 + 30·rows |
  | *Empty* | “No active boxes. Open Settings to add some.” | 60 |

- **Double-click a box** to open its own detail screen (see below). The header subtitle reminds you: *“double-click a box: options”*.
- The drawer height follows its content up to the primary work area minus margins; when it does not fit, the **mouse wheel** scrolls the content and a thin scrollbar is drawn.
- **In-app Settings** (sliders button in the drawer header, or right-click → *Configure panel…*):
  - **Application:** *Start with Windows* toggle and interface **language** (`Auto (Windows)`, `Español`, `English`). `Auto` follows the Windows display language (Spanish if the primary language is Spanish, English otherwise). The change applies instantly;
  - **Windows taskbar:** choose **traypop + Windows taskbar** (default) or **Only traypop**. In *Only traypop* the whole Windows taskbar (Start, search, app buttons and the system tray with network, volume, clock/date and tray icons) is hidden immediately while traypop runs, and restored when you pick the other option or when traypop exits. Saved as `[tray] mode = "traypop_only"` in the sidecar (this also clears a legacy `[window] hide_tray = true`);
  - **Hot zones:** master toggle “Open when hovering the zones”, each of the 6 zones, thickness (1–40 px);
  - **Animation:** enabled, duration (0–600 ms in the UI slider; the TOML accepts up to 2000), style and easing;
  - **Info boxes:** move up (↑), move down (↓), remove (×) and add missing ones. The UI prevents removing the last box or the last zone while hot zones are enabled. **Reset order** stages the default order (Network, Performance, Audio, Clock & date, Media, Profiles) as a preview tagged “default” and waits for **Confirm** (or **Cancel**) before applying and saving it;
  - everything is applied and saved **instantly** to `config.ui.toml` (see [Configuration](#configuration)); *Back* returns to the main view.
- **Persistence without touching the main TOML:** UI settings are stored in a sidecar `config.ui.toml` next to the configuration file and applied on top at startup and on every live reload.
- **Classic bar mode** (`hotzones.enabled = false`): the app starts with the always-visible bar at the bottom-right and its classic panels (mixer, network, calendar, performance, media); *Configure panel…* opens the same drawer on the Settings screen and closing it returns to the bar.

### Per-box detail screens (double-click a box)

Double-clicking anywhere on a box (outside its own buttons/sliders) opens a detail screen for that box inside the same drawer, with *Back* to return to the main view. Every detail screen shows live data, has its own options and saves them to the sidecar immediately:

| Box | Detail screen |
|---|---|
| **Network** | *This connection*: big ↓/↑ rates, kind badge, adapter card with description, link speed, IP + gateway and **Copy IP**. *Other active adapters*: up to 2 more adapters with IP, live rates and a Copy button. Toggle **Show IP and gateway in the box** (`[cards] network_details`) to hide them on streams. |
| **Performance** | **Box metrics** chips to add/remove CPU, RAM, GPU and VRAM from the box (at least one stays; saved in `telemetry.metrics`, always kept in canonical order). 2×2 big cards with values, subtitles and bars, and the **busiest processes** (top 5) with PID, CPU %, RAM and an end-process button. |
| **Audio** | Master volume box (mute, percentage, slider), **Output** and **Input** device chips (click to change the default endpoint), and the full **per-app mixer** (volume sliders + per-app mute). Devices and sessions are refreshed only while this screen is open. |
| **Clock & date** | Format chips (`24 h`, `24 h + s`, `12 h`, `12 h + s`), **Show date** and **Show ISO week** toggles that also drive the dashboard box, and a **monthly calendar** with ‹ › navigation and *Today*. |
| **Media** | Large now-playing card (source app, title, artist, album) with big previous / play-pause / next controls, and the **Show the box while paused** toggle (`[media] show_when_paused`). Without a session it explains that any app playing media will show up here. |
| **Profiles** | All configured profiles (up to 6) with their output/refresh/volume summary and an **Apply** button (the active one is marked *Active*); with no profiles it shows a short guide with a ready-to-copy `[[profiles]]` example. |

### Classic bar (order and visibility configurable)

> Shown when `[hotzones] enabled = false`. Its modules are the same boxes as in the drawer.

<p align="center">
  <img src="docs/screenshots/classic-bar.png" alt="traypop classic bar" width="640">
</p>

| Module | TOML key | Compact | Click |
|---|---|---|---|
| Network | `net` | Wi-Fi/Ethernet icon (arcs by signal), ↓/↑ in KB/s or MB/s | Network panel |
| Telemetry | `telemetry` | Configurable CPU / RAM / GPU / VRAM columns | Performance panel |
| Audio | `audio` | Speaker, %, bar; wheel ±2 %, middle click mute, click/drag on bar | Mixer panel |
| Clock | `clock` | Time + date + optional ISO week chip | Monthly calendar |
| Media | `media` | Note icon, title and artist; **hidden when there is no SMTC session** | Media controls panel |
| Profiles | `profiles` | Active profile name and `n/total`; **hidden without `[[profiles]]`** | Applies and cycles to the next profile |

Modules are drawn in `[modules] order`; removing a key hides that module. The bar keeps its bottom edge fixed and **panels grow upward inside the same window** (no extra windows), with an `×` button to close them. A small amber dot flags configuration or status errors.

### Audio (WASAPI / Core Audio)

- Real Windows master volume, mute, wheel, middle click and draggable bar.
- **Per-app mixer** (EarTrumpet style): active sessions with process name/icon, individual volume (`ISimpleAudioVolume`) and per-session mute.
- **Quick output/input device picker**; changing the default uses `IPolicyConfig::SetDefaultEndpoint` for all three roles (console, multimedia, communications).
- Runs in its own COM MTA thread; the UI only exchanges commands and snapshots over channels.

### Network (IP Helper + WLAN API)

- Active adapters with name, description, kind (Ethernet/Wi-Fi/Other), local IPv4, gateway, link speed and ↓/↑ traffic per adapter and aggregate.
- Wi-Fi signal (0–100 quality via `WlanQueryInterface`), reflected in the icon arcs.
- Panel with up to three active adapters and a **Copy IP** button (Win32 clipboard, no extra dependency).

### Clock and calendar

- Configurable `chrono` format (`%H:%M`, `%H:%M:%S`, `%d/%m/%Y`, `%V`…), optional ISO week chip and repaint aligned to the second/minute.
- Monthly calendar (Monday–Sunday weeks), ‹ › navigation and a **Today** button, with today highlighted. Month, weekday and date names follow the interface language.

### Telemetry and processes

- Configurable compact indicator: `metrics = ["cpu", "ram", "gpu", "vram"]` (pick subset and order).
- CPU (`GetSystemTimes`), RAM (`GlobalMemoryStatusEx`), GPU usage and dedicated VRAM via English PDH counters (`\GPU Engine(*)\Utilization Percentage`, `\GPU Adapter Memory(*)\Dedicated Usage`).
- Panel with CPU/RAM/GPU/VRAM cards and the **top 5 processes** by CPU (tie-break by RAM) with PID, CPU %, MB and a button to **end the process** (`TerminateProcess`; PIDs 0/4/self are protected).
- Process enumeration runs less often (`process_poll_ms`) than metrics.

### Quick audio + display profiles

```toml
[[profiles]]
name = "Desktop"
output_device = "G733"          # endpoint name substring or id
input_device = "Microphone"
refresh_hz = 0                  # 0 = leave the display alone
volume = 0.40

[[profiles]]
name = "TV"
output_device = "HDMI"
refresh_hz = 60
```

Clicking the `profiles` module applies the next preset: output/input device, master volume and primary display refresh rate (`ChangeDisplaySettingsExW`, pre-validated with `CDS_TEST`). Errors are flagged by the amber dot; audio ones also show in the mixer panel.

### Compact media (Windows Media Session / SMTC)

- Dedicated thread with WinRT: `GlobalSystemMediaTransportControlsSessionManager`, `GetCurrentSession`, properties (title, artist, album), status and controls.
- Compact module with title/artist; panel with title, artist, album, source app and vector **previous / play-pause / next** buttons (enabled per `PlaybackControls`).
- Without a relevant session (Playing/Paused/Opened/Changing) the module and its panel disappear.

### Game / fullscreen mode

- `foreground::is_fullscreen_app_foreground()` detects a foreground window of another process covering the monitor that is neither maximized nor minimized and not the desktop/shell.
- When detected: hides overlay and acrylic, discards any open drawer, sets `paused = true` (the five workers — audio, network, telemetry, media and hot zones — stop polling and requesting repaints) and only checks the foreground every `fullscreen_check_ms`.
- Leaving fullscreen refreshes the services. In classic mode the bar comes back; in hot zone mode the app stays hidden until the mouse re-enters a zone (events received during fullscreen are discarded).
- Can be disabled with `pause_on_fullscreen = false`.

### Full theming via TOML

- Colors `#RRGGBB`/`#RRGGBBAA`, opacity, radius, `padding_x`, `padding_y`, `module_gap`, font sizes and **typography** (`font_body`, `font_display`: presets `segoe`, `segoe-semibold`, `cascadia`, `cascadia-mono`, `consolas`, `consolas-bold`, `default`, or a path to a `.ttf`/`.otf`).
- Pure/OLED dark theme possible with `background = "#000000"` and `acrylic = false`.
- Everything (including fonts and profiles) live-reloads with a 180 ms debounce; an invalid configuration keeps the last good one.

### Window, tray and safe exit

- `WS_POPUP` + `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE`: out of Alt+Tab and the taskbar, never steals focus, stays on top.
- Exact physical anchoring (`SetWindowPos`) with DPI scaling; `work_area` respects the taskbar even when auto-hidden (`SHAppBarMessage(ABM_GETTASKBARPOS)`); `screen` uses the whole monitor.
- **Only traypop / taskbar hiding (`[tray] mode = "traypop_only"`, or `[window] hide_tray = true`):** on Windows 11 the system tray (network, volume, clock/date, overflow chevron and app tray icons) is XAML content of the taskbar, not separate windows: hiding `TrayNotifyWnd` alone does nothing and clipping the taskbar's window region leaves the bar cut in half with third-party tray widgets (battery/headset strips) and the desktop showing through. For a clean result traypop hides the **whole taskbar** (`Shell_TrayWnd` and every `Shell_SecondaryTrayWnd`) with `ShowWindow(SW_HIDE)`; no strip, widget or tray icon remains. A 1-second watchdog (`maintain_system_tray` → `TrayController::ensure`) re-hides it if Explorer re-shows or recreates the taskbar (e.g. after an Explorer restart or on a new display). Hidden taskbars are marked with the window property `traypop.taskbar_hidden`; `restore_tray` shows them again on normal exit (`on_exit`/`Drop`), *Quit* menu, switching back to *traypop + Windows taskbar*, `panic` (hook + `panic = "unwind"`) and Ctrl+C/console close (`SetConsoleCtrlHandler`), with a final cleanup in `main`. If traypop is killed while the taskbar is hidden, the next launch clears the marker and shows the taskbar again.
- In hot zone mode the overlay is created hidden (`with_visible(false)`) and only shown while the panel is open; closing hides it again without destroying the window or the event loop.
- A Win32 subclass on the overlay forwards `WM_NCACTIVATE` with `lParam = -1` so Windows does not paint a classic title bar strip over the app while the native context menu is open.
- Native context menu (in the selected language): *Reload configuration*, *Configure panel…* (opens the drawer on Settings), *Open config.toml* (Notepad), *Quit*.

## Build and run from source

Requirements: Windows 11, stable Rust ≥ 1.95 (`eframe 0.38.1`) and, for the installer, [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup`).

```powershell
# With the commented template
cargo run --release -- --config config.example.toml

# Or with your own copy (live reload watches this file)
Copy-Item config.example.toml config.toml
cargo run --release -- --config config.toml

# Lint and tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Installer + portable ZIP + SHA-256 in dist\ (builds the release and calls ISCC)
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

Without `--config` the app uses `%APPDATA%\traypop\config.toml` (created from the template on first start). `cargo run --release` opens no console; use `cargo run` (debug) for logs.

> **How to use it with the default configuration:** the app starts hidden (no bar, no tray icon). Move the mouse to the **top, left or right edge** of the screen and the panel opens next to that zone; move the mouse away and it closes. The pin button in the header keeps it open; the sliders button (or right-click → *Configure panel…*) opens Settings. If you prefer the always-visible classic bar, set `enabled = false` under `[hotzones]` or turn the zones off in Settings.

```text
USAGE:
    traypop [OPTIONS]

OPTIONS:
    -c, --config <path>   TOML config file (default %APPDATA%\traypop\config.toml)
    -h, --help            Show help and exit
    -V, --version         Show the version and exit
```

## Interaction

| Area / gesture | Action |
|---|---|
| Move the mouse to an edge hot zone (hot zone mode) | Open the drawer next to that zone, with animation |
| Leave the panel and the zones (main view, opened by a zone, not pinned) | Close with animation after `close_delay_ms` |
| Pin button in the drawer header | Keep the panel open when the mouse leaves (toggle, saved) |
| Double-click a box (anywhere outside its buttons/sliders) | Open that box's detail screen: extra info and its own options |
| Sliders button in the drawer header | Open Settings (application, Windows taskbar, zones, animation, boxes, reset order) |
| *Back* / `×` in the drawer | Return to the main view / close the panel (or leave a box detail screen) |
| Mouse wheel inside the panel | Scroll the boxes when they do not fit |
| *Copy IP* / speaker / slider / media controls / profile chip | Copy IP, mute, set volume, play-pause, apply profile… |
| Mouse wheel over audio | ± `scroll_step` (0.02 by default) |
| Middle click on audio | Toggle master mute |
| Click or drag on the audio bar | Set absolute master volume |
| Click on the audio icon/percentage | Open/close mixer and devices |
| Click on network / telemetry / media | Open/close its panel |
| Click on the clock | Open/close the calendar |
| Click on profiles | Apply the next profile and cycle |
| Click on `×` of a panel | Close the panel and restore the bar height |
| Right click anywhere | Native menu (reload, configure panel, open config, quit) |
| Save `config.toml` | Live reload |

## Configuration

Full commented reference in [`config.example.toml`](config.example.toml). Section summary:

- `[window]`: `anchor` (`work_area`/`screen`), margins, `width` (640 by default), `height`, `acrylic`, `hide_tray`, `no_activate`.
- `[theme]`: colors, `acrylic_wash`, `panel_opacity`, `corner_radius`, `font_body`, `font_display`, sizes (`clock_size`, `date_size`, `volume_size`, `label_size`), `padding_x`, `padding_y`, `module_gap`.
- `[ui]`: `language` (`auto`, `es`, `en`).
- `[tray]`: `mode` (`both` = traypop + Windows taskbar and system tray, default; `traypop_only` = only traypop, hiding the whole Windows taskbar while traypop runs).
- `[cards]`: `network_details` (`true` by default; show the IP + gateway line in the Network box).
- `[modules]`: `order = ["net", "telemetry", "audio", "clock", "media", "profiles"]`.
- `[clock]`: `format`, `date_format`, `show_date`, `show_week`.
- `[volume]`: `scroll_step`, `poll_ms`.
- `[network]`: `poll_ms`.
- `[telemetry]`: `metrics`, `poll_ms`, `process_poll_ms`, `top_processes` (1–5).
- `[media]`: `poll_ms`, `show_when_paused` (`true` by default; the Media box is hidden while paused when `false`).
- `[behavior]`: `pause_on_fullscreen`, `fullscreen_check_ms`.
- `[hotzones]`: `enabled` (`true` by default), `thickness` (1–40), `zones` (`top_left`, `top_right`, `left_top`, `left_bottom`, `right_top`, `right_bottom`), `open_delay_ms` (0–2000), `close_delay_ms` (0–5000).
- `[animation]`: `enabled`, `duration_ms` (0–2000), `style` (`slide`, `fade`, `slide_fade`), `easing` (`linear`, `ease_out_cubic`, `ease_in_out_cubic`, `ease_out_back`).
- `[drawer]`: `width` (300–640, default 420), `margin` (0–80, default 12), `pinned` (default `false`).
- `[[profiles]]`: `name`, `output_device`, `input_device`, `refresh_hz`, `volume`.

**Settings saved from the UI (`config.ui.toml`).** Everything changed in the Settings screen or in a box detail screen (language, taskbar mode, legacy `window.hide_tray`, hot zones, animation, pin state, box order, metric selection, clock format/date/week, network IP line, media-when-paused) is written to a separate file next to the main TOML: `config.toml` → `config.ui.toml` (in general, the same path with the extension replaced by `ui.toml`). The installer's "Where should traypop appear?" page also writes this sidecar, and only when you change the default selection (zones, classic bar or *Only traypop*). The main TOML is never rewritten by the app, so your comments stay intact; the sidecar is applied **on top** at startup and on reload. While that sidecar exists, its sections (`ui`, `tray`, `window.hide_tray`, `cards`, `clock`, `hotzones`, `animation`, `drawer`, `media`, `telemetry`, `modules`) take priority over the main TOML; delete `config.ui.toml` if you want to control those sections from `config.toml` again. An invalid sidecar is ignored with a warning (amber dot and stderr) while keeping the main TOML configuration.

Notes:

- For a full system-tray replacement in classic bar mode: `anchor = "screen"`, `hide_tray = true` and adjust `margin_y` to your taskbar height (since 0.3.1 `hide_tray` hides the whole Windows taskbar cleanly while the classic bar is running). On Windows 11 with an auto-hidden taskbar, `work_area` is safer.
- **`Only traypop` (`[tray] mode = "traypop_only"`) vs. `[window] hide_tray = true`:** both hide the entire Windows taskbar (Start, search, apps, system tray and any third-party tray widgets) while traypop runs; `[tray] mode` is what Settings edits and `hide_tray` remains for classic-bar setups. Nothing of the taskbar is left on screen — no clipped bar, no tray leftovers.
- In `Only traypop` mode the app wakes once per second to re-check the taskbar (Explorer restart, display changes, Explorer re-showing it). CPU cost is negligible.
- Hot zones use the effective primary work area (same as `anchor = "work_area"`), so they do not trigger on the strip of an auto-hidden taskbar.
- `chrono`'s `%a`/`%A`/`%b` formats are English (the `unstable-locales` feature is not enabled); numeric ones are language-neutral. The drawer's own long date and calendar use the interface language.
- `acrylic = true` uses DWM's rounded silhouette (≈ 8 logical px, or square if `corner_radius < 2`). With `acrylic = false` the TOML radius is honored exactly.

## Project structure

```text
traypop/
├── Cargo.toml / Cargo.lock
├── build.rs                    # Windows .exe resources (icon and version info)
├── config.example.toml         # commented template (embedded with include_str!)
├── LICENSE                     # MIT
├── README.md
├── assets/                     # icon.png / icon.ico / icon-64.rgba (app icon)
├── installer/
│   ├── traypop.iss             # Inno Setup 6 script (per-user installer, English/Spanish, wizard page)
│   ├── wizard-large.bmp        # branded wizard side image (icon + wordmark)
│   ├── wizard-small.bmp        # branded wizard corner icon
│   ├── LEEME.txt               # bilingual guide shown by the installer
│   └── RELEASE_NOTES.md        # release notes template ({{VERSION}})
├── scripts/
│   └── build-installer.ps1     # release build + Inno Setup + portable ZIP + SHA-256 in dist\
├── .github/workflows/
│   ├── ci.yml                  # fmt, clippy and tests on windows-latest
│   └── release.yml             # build + installer + ZIP + attestation + release on v* tags
├── docs/
│   ├── ARQUITECTURA.md         # architecture notes (Spanish)
│   └── screenshots/            # images used in this README
└── src/
    ├── main.rs                 # CLI, DPI, icon, NativeOptions, startup and safe shutdown
    ├── app.rs                  # eframe::App: classic bar, animated drawer, hot zones, profiles, game mode, live reload
    ├── config.rs               # serde model, defaults, validation, loading and UI sidecar
    ├── config_watcher.rs       # notify on the parent directory + debounce
    ├── i18n.rs                 # interface languages (Spanish / English) and text selector
    ├── state.rs                # backend↔UI contracts (Audio/Network/Telemetry/MediaSnapshot)
    ├── platform/               # pure Windows backend (no egui)
    │   ├── audio.rs            # WASAPI master, sessions, devices, IPolicyConfig
    │   ├── network.rs          # IpHelper (GetIfTable2/GetAdaptersAddresses) + WLAN
    │   ├── telemetry.rs        # CPU/RAM/PDH GPU + processes + TerminateProcess
    │   ├── media.rs            # SMTC WinRT on its own thread
    │   ├── hotzones.rs         # hot zone polling (GetCursorPos) and sketch geometry
    │   ├── locale.rs           # Windows display language (GetUserDefaultUILanguage)
    │   ├── autostart.rs        # "Start with Windows" (HKCU\...\Run\traypop)
    │   ├── display.rs          # refresh rate (ChangeDisplaySettingsExW)
    │   ├── foreground.rs       # fullscreen detection
    │   ├── clipboard.rs        # copy text (Win32)
    │   ├── process.rs          # process name by PID
    │   ├── tray.rs             # Windows taskbar hide/restore (Shell_TrayWnd) + watchdog + panic hook + Ctrl+C
    │   └── win32.rs            # styles, DWM, WM_NCACTIVATE subclass, anchoring/DPI, drawer geometry, menu, AcrylicBackdrop
    └── ui/                     # presentation (egui); no Win32 or COM
        ├── theme.rs            # tokens + configurable font loading
        ├── icons.rs            # vector icons (speaker, wifi, ethernet, note, pin, etc.)
        ├── widgets.rs          # buttons, slider, bars, truncation, speed formatting
        ├── drawer.rs           # slide-out panel: header (pin/settings/close/back), double-click and info boxes
        ├── card_details.rs     # per-box detail screens (Network, Performance, Audio, Clock, Media, Profiles)
        ├── settings.rs         # Settings screen (application, Windows taskbar, zones, animation, boxes, reset order)
        ├── modules/            # compact modules of the classic bar
        │   ├── clock.rs, volume.rs, network.rs, telemetry.rs, media.rs, profiles.rs
        └── panels/             # classic bar panels
            ├── mod.rs          # shared panel shell (header, close, separator)
            ├── mixer.rs, network.rs, calendar.rs, telemetry.rs, media.rs
```

Strict separation: `ui/**` never imports `windows`; `platform/**` does not draw and knows nothing about egui (only the `egui::Context` handle the workers use to request repaints). Flows, contracts and decisions are detailed in [`docs/ARQUITECTURA.md`](docs/ARQUITECTURA.md) (Spanish).

## Dependencies (`Cargo.toml`)

| Crate | Version | Features | Use |
|---|---|---|---|
| `eframe` | 0.38.1 | `glow`, `default_fonts` (no defaults) | OpenGL rendering; no `wgpu`, `accesskit`, `clipboard` or web backend |
| `windows` | 0.101.0 | `std` + WinRT (`Foundation`, `Foundation_Collections`, `Media_Control`, `Media_MediaProperties`) + selected Win32 features | Core Audio, IpHelper, WLAN, PDH, processes, DWM, registry, display language, display, clipboard, SMTC |
| `chrono` | 0.4.46 | `clock`, `std` | Local time and calendar |
| `serde` / `toml` | 1.0.230 / 1.2.3 | `derive`+`std` / `parse`+`serde` | Configuration |
| `notify` | 9.0.1 | no defaults | Live reload (`ReadDirectoryChangesW`) |
| `raw-window-handle` | 0.6.2 | — | Get the `HWND` from `CreationContext` |
| `winresource` (build) | 0.1 | — | Icon and version info of the `.exe` (`build.rs`, Windows only) |

Release profile: `opt-level = "s"`, `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "unwind"` (needed to restore the tray on `Drop`/panic).

## Measured performance

Release build, Windows 11 Pro 26200, RTX 4070 Ti SUPER, 2560×1440, `config.example.toml` with every service active (audio, network, telemetry+processes, SMTC, hot zones and fullscreen check):

| Metric | Result |
|---|---|
| Binary (`traypop.exe`, v0.3.1 CI release build inside the portable ZIP) | **5.53 MiB** (5 794 304 bytes) |
| Installer (`traypop-0.3.1-windows-x86_64-setup.exe`) | **3.87 MiB** (4 061 153 bytes; Inno Setup LZMA2/max) |
| Portable ZIP (`traypop-0.3.1-windows-x86_64-portable.zip`) | **2.51 MiB** (2 630 147 bytes; ZIP with `traypop.exe`, `traypop.ico`, README, LICENSE and template) |
| Startup in hot zone mode | hidden window created **20–35 ms** after process start (3 warm runs) |
| Startup in classic mode (`enabled = false`) | bar visible at **126–155 ms** (3 warm runs, measured from process creation) |
| First open from a zone (80 ms delay + 220 ms animation) | window visible at **198–230 ms** after entering the zone; full animation in ~430 ms |
| CPU idle in hot zone mode (hidden) | **141–188 ms per 15 s** ≈ 0.9–1.3 % of one core (25 ms zone worker + 4 workers) |
| CPU with the drawer open and mouse inside | **312 ms per 15 s** ≈ 2.1 % of one core (5 fps repaint fallback + workers) |
| CPU in classic mode (bar visible) | **94 ms per 15 s** ≈ 0.6 % of one core |
| Memory right after start (hot zones, acrylic helper not created yet) | WS 79–81 MB · private 70–74 MB |
| Memory after opening/closing the drawer (acrylic helper created) | WS 94–97 MB · private 88–93 MB · private WS 56–60 MB |
| Memory in classic mode | WS 85.3 MB · private 77.8 MB · private WS 47.9 MB |
| Threads / handles | 20–21 / 438–443 |

### About the < 15 MB and < 100 ms goals

- **RAM:** not met with `eframe` + OpenGL and five workers. Right after start in hot zone mode it uses 79–81 MB WS (70–74 MB private); once the acrylic helper window is created on first drawer open it grows to 94–97 MB WS (88–93 MB private; 56–60 MB private WS). Classic mode stays at 85.3 MB WS / 77.8 MB private / 47.9 MB private WS. Most of it is still the graphics context/driver plus WinRT/PDH and the threads. To go below 15 MB, egui would have to be replaced by Win32 + Direct2D/DirectWrite or GDI; the backend and configuration could be kept.
- **Startup:** the hidden hot zone window is ready in 20–35 ms; the classic bar takes 126–155 ms to show up (creating the OpenGL context and painting the first frame). The first cold start measured in an earlier version took 190 ms due to DLL/context loading.
- **CPU:** in hidden hot zone mode the UI thread sleeps; the extra cost over classic mode (~0.4–0.7 % of a core) is the zone worker polling `GetCursorPos` every 25 ms. With the drawer open there is a 5 fps repaint fallback (auto-close no longer polls at 25 fps: the mouse-leave event wakes egui and a single repaint is scheduled for the end of `close_delay_ms`). In game/fullscreen mode every worker pauses and CPU drops to practically 0. To reduce idle CPU further, raise `poll_ms`/`process_poll_ms`, turn hot zones off or remove modules/services.
- **Animation smoothness:** during the open animation `GetWindowRect` sampled every ~1 ms shows 14 distinct positions in ~200 ms (one every ~15 ms, ~64 fps) with the vsync-driven loop, versus 7 positions in ~190 ms (~32 fps) with the previous fixed 16 ms timer. Window moves are skipped when the placement did not change (fade-only frames).
- Figures depend on the machine, GPU, session and process count; measure on your own hardware.

## Transparency and acrylic

- **`acrylic = false`** is verified end to end: the OpenGL framebuffer composites alpha per pixel, with real rounded corners and the exact radius from the TOML. Recommended for pure OLED (`background = "#000000"`).
- **`acrylic = true`** creates a native GPU-less helper window with `DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW` right behind the overlay (DWM does not compose the backdrop reliably over an OpenGL surface; the same reason GPUI/Zed uses the official DWM API in its renderer). The API was validated with a native test window (real blur over color strips). During the test session this machine switched to a DWM fallback state (solid gray) and the blur could not be re-validated over the helper; if that happens to you, use `acrylic = false`.
- Acrylic never injects DLLs into `explorer.exe` and uses no undocumented APIs for it.
- With the drawer, fade styles (`fade` / `slide_fade`) hide the acrylic during the animation (it cannot blend with the overlay) and show it once the opening completes; pure `slide` keeps it aligned on every frame. The overlay is per-pixel transparent, so the fade looks the same with `acrylic = true` or `false`.

## Honest limitations and notes

- **Hot zones:** only on the primary monitor and its effective work area; there is no zone on the bottom edge. Polling is 25 ms (minimum latency ≈ 25 ms + `open_delay_ms`), so a very fast brush against the edge may not open the panel. Zones are invisible and chosen from the six in the sketch.
- **Fullscreen detection in hot zone mode:** with the drawer closed the UI thread sleeps until a zone event, the watcher or the end of a pause wakes it; the foreground check runs on wake-up, before opening. If an app goes fullscreen while the drawer is open, it hides and discards the drawer on the next check (`fullscreen_check_ms`).
- **Auto-close:** only applies to the Dashboard opened by a zone, and only while the pin is off; Settings and panels opened from *Configure panel…* never close by themselves (use × or *Back*). After returning from Settings to the Dashboard, if the mouse is outside the panel the auto-close starts counting. The pin state is global (saved in `config.ui.toml`), not per zone.
- **Sidecar `config.ui.toml`:** while it exists, its sections `ui`, `tray`, `window.hide_tray`, `cards`, `clock`, `hotzones`, `animation`, `drawer`, `media`, `telemetry` and `modules` take priority over `config.toml`; edits to those sections in the main TOML are not visible until you delete the sidecar. The app never rewrites `config.toml`.
- **Settings UI:** the slider allows 0–600 ms of animation duration (the TOML accepts up to 2000) and zone thickness 1–40; there is no drag-and-drop reordering (↑/↓ buttons) and no full "reset all settings" button (*Reset order* only resets the box order, with confirmation). Changes are applied and saved instantly, with no Save button.
- **Language:** Spanish and English are available. `auto` only distinguishes Spanish vs. everything-else (English), it does not read other Windows languages. Switching the language does not rewrite `config.toml` dates (their `chrono` formats stay as configured).
- **Start with Windows:** writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\traypop` with the path of the running executable. If you move the portable exe, toggle it off and on again (the app reports it as off if the registry entry points to another path). The installer removes the entry on uninstall.
- **Drawer scroll:** implemented (mouse wheel + scrollbar) for screens where the content does not fit; on the test machine (2560×1440 at 100 %) everything fits (the Settings screen is now ~940 logical px tall with the Windows taskbar and box-order sections), so scrolling with overflowing content was not exercised live.
- **Windows taskbar mode (`Only traypop`):** verified live on Windows 11 25H2 (build 26200) with a bottom, auto-hiding taskbar: choosing *Only traypop* hides the whole Windows taskbar (`Shell_TrayWnd` with `ShowWindow(SW_HIDE)`), so the taskbar strip, tray icons, clock/date, overflow chevron, third-party tray widgets and Start/search/app buttons all disappear cleanly — no leftover strips, widgets or clipped bar. The taskbar returns on exit, when switching back to *traypop + Windows taskbar*, or on the next launch after a forced kill (the hidden state is marked with a window property). Because the Start button and taskbar app buttons are hidden in this mode, use Alt+Tab/Win+Tab and traypop's own hot zones; switch back in Settings → Windows taskbar or quit traypop to get the taskbar back. Not tested with a side/top taskbar, multiple monitors or after an Explorer restart (a 1-second watchdog re-hides the taskbar if Explorer re-shows or recreates it).
- **GPU temperature:** not shown; GPU usage and dedicated VRAM come from PDH. Reading temperature needs NVML/ADL or similar (external dependency).
- **Wi-Fi:** signal is queried through the WLAN API; the test machine had no Wi-Fi adapter, so only the Ethernet/virtual path was validated. Active virtual adapters (ZeroTier, VirtualBox, etc.) also show up in the network panel.
- **Audio sessions:** the classic mixer panel has no scrolling; if there are more sessions/devices than fit, the first ones are shown (devices sorted with the default first; sessions by name).
- **Network:** the classic panel shows at most three active adapters.
- **Media:** the source app name depends on what SMTC publishes; play/pause and previous/next were tested and share the same `TrySkip*Async` path.
- **Profiles:** changing the refresh rate may make Windows reposition the cursor momentarily. Device filters match by exact id or name substring (case-insensitive).
- **Single monitor:** anchoring, hot zones and the drawer use the primary monitor.
- **No single instance:** two instances could fight over the taskbar hidden state (and the `Run` value); opening a second instance while one hides the taskbar can briefly show it before the 1-second watchdog re-hides it or its marker is cleared.
- **Calendar:** no keyboard navigation or date selection; only previous/next month and Today.
- **Unsigned binary:** SmartScreen may warn; heuristic engines also flag unsigned installers (this is why Rustyard installs from the portable ZIP).

## Verification performed

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and **33 unit tests** green (adds zone geometry, DPI scaling, degenerate areas, UI sidecar round-trip/validation including `language`/`tray`/`pinned`, language resolution and translated labels, tray-mode parsing, Windows autostart path matching, taskbar class matching, calendar month titles in both languages).
- Manual tests on Windows 11 (final release and debug builds):
  - **v0.3.0–v0.3.1 (box detail screens, installer guide, Windows taskbar mode, smooth fade):**
    - **Detail screens (debug, live data):** double-clicking each box opened its screen and *Back* returned to the Dashboard; drawer height followed `card_height` (Telemetry 12,12–432,602; Audio 658; Clock 534; Media 330; Network 442; Profiles empty 278). Performance chips removed/added `cpu`/`vram` in `[telemetry] metrics` (last metric kept); Clock presets changed `format` to `%H:%M:%S` and toggles wrote `show_week = true`, `show_date = false`; Network toggle wrote `network_details = false` and the box hid its IP/gateway line; Audio rendered master volume, output/input device chips and the per-app mixer (details refreshed only while the screen is open); Media rendered large controls/empty state; Profiles showed the `[[profiles]]` hint when empty and with 3 profiles in `config.toml` the dashboard listed chips, the detail screen showed all three and *Apply* on “Night” marked it *Active*.
    - **Profiles box and reset order:** with no `[[profiles]]` the box still appears in the configured order with the “Add `[[profiles]]`…” hint; Settings → *Reset order* shows the default order preview with *Confirm*/*Cancel*; *Cancel* kept the order, moving Clock up twice produced `["net","clock","telemetry","audio","media","profiles"]`, and *Reset* + *Confirm* saved `["net","telemetry","audio","clock","media","profiles"]`.
    - **Smooth fade handoff (`acrylic = true`):** sampling open/close frames showed the acrylic helper window appearing at `progress ≥ 0.6` (`y = −20` in the slide, helper visible) and following the panel while the solid overlay fill crossfaded out via `veil`; closing kept the helper until the final part of the animation.
    - **Windows taskbar / Only traypop (v0.3.1; Windows 11 25H2 build 26200, 2560×1440, bottom auto-hiding taskbar):** selecting *Only traypop* in Settings wrote `[tray] mode = "traypop_only"` and hid the taskbar immediately (`IsWindowVisible(Shell_TrayWnd) = false`, window property `traypop.taskbar_hidden` set); the desktop/browser filled the screen to the bottom edge with no chopped taskbar, no tray icons/clock/date and no third-party battery strips left. Switching back to *traypop + Windows taskbar* showed the taskbar again at its auto-hidden position (`rect 0,1438–2560,1486`, marker removed); hovering the bottom edge revealed it (`0,1392–2560,1440`) and it hid again when leaving. Selecting *Only traypop* while the taskbar was revealed hid it too. Launching with `traypop_only` in the sidecar hid the taskbar at startup; `WM_CLOSE` restored it; externally showing the taskbar (`ShowWindow(SW_SHOW)`) was corrected by the 1-second watchdog (hidden again within ~2 s); after a forced kill the taskbar stayed hidden and the next launch with `mode = "both"` cleared the marker and showed it, while launching with `traypop_only` hid it again. The earlier v0.3.0 region-clip approach was discarded after it left the bar cut in half with leftover tray widgets (v0.3.1 fix).
    - **Installer guide and branding:** the new wizard page (“¿Dónde quieres que aparezca traypop?”) rendered all six zone checkboxes, the classic-bar checkbox and *Only traypop* with its hint and the branded corner icon; a silent test build with *Only traypop* checked wrote `[tray] mode = "traypop_only"` to `%APPDATA%\traypop\config.ui.toml`; with 4 zones + *Only traypop* it wrote `[hotzones] zones = [...]` and `[tray]`; launching the debug build with that installer-written sidecar hid the taskbar at startup; the setup, uninstaller and `traypop.exe` keep `assets/icon.ico` and the portable ZIP now includes `traypop.ico`.
    - **v0.3.0 release installer (CI artifact):** silent default install (`/VERYSILENT`) exit 0; `%LOCALAPPDATA%\Programs\traypop` contains `traypop.exe` (5 794 816 bytes, `--version` → `traypop 0.3.0`), `config.example.toml`, `README.md`, `LICENSE`, the updated `LEEME.txt` and `unins000.exe/.dat`; Start Menu shortcut present, *Apps & Features* `DisplayVersion = 0.3.0`, no sidecar written by default; the portable ZIP's `traypop.exe --version` prints `traypop 0.3.0` and `--help` mentions the Only traypop mode.
    - **v0.3.1 release installer (CI artifact):** silent upgrade over 0.3.0 (`/VERYSILENT`) exit 0; installed `traypop.exe` is 5 794 304 bytes and `--version` prints `traypop 0.3.1`, *Apps & Features* `DisplayVersion = 0.3.1`; an existing `%APPDATA%\traypop\config.ui.toml` was preserved untouched (same SHA-256 before/after); installed `config.example.toml` and `LEEME.txt` carry the new whole-taskbar wording; the portable ZIP's `traypop.exe --version` prints `traypop 0.3.1`.
  - **Hot zones + drawer (release):**
    - opening from `top_left`, `top_right`, `right_bottom` and `left_bottom` anchors the panel to the right corner (e.g. `top_right` → 2128,12–2548,686; `right_bottom` → 2128,706–2548,1380), visible 198–230 ms after entering the zone;
    - slide animation verified by sampling `GetWindowRect` every ~30 ms: top edge `y = −525 → −320 → −173 → −71 → −19 → 5 → 11 → 12`; right edge `x = 2537 → 2392 → 2283 → 2208 → 2163 → 2138 → 2133 → 2128`; v0.2.0 vsync loop sampled every ~1 ms: 14 distinct positions in ~200 ms (`y = −621 → −510 → −389 → −306 → −220 → −163 → −107 → −72 → −38 → −16 → −3 → 6 → 10 → 12`);
    - auto-close with `close_delay_ms = 300`: stays open while the mouse is inside; after leaving it is still visible at 124–232 ms, starts closing at ~300 ms (`y = 3` / `x = 2134`) and is hidden by ~540–640 ms; with `close_delay_ms = 5000` (debug) still visible at 1.5 s and hidden at 6.1 s; re-entering during the close (400 ms outside) cancels and reopens;
    - **pin:** clicking the pin button writes `pinned = true` to the sidecar; with the mouse outside for 1.5 s the drawer stays open; clicking it again writes `pinned = false` and the auto-close works again from the next mouse leave;
    - × always closes; Settings never auto-closes (1.5 s with the mouse outside and still open); *Back* returns to the Dashboard and leaving then auto-closes (hidden at 1.2 s);
    - boxes with real data: Network (IP 192.168.4.2, gateway, *Copy IP*), Performance (CPU/RAM/GPU), Audio (100 %, G733, slider), Clock (time, week 52, long date) and Media (SMTC title/artist/album with controls);
  - **Settings, language, autostart and persistence:**
    - changing style (`slide`), duration (266 ms), removing Network and moving Audio up from the UI writes the sidecar and after a restart the panel shows Audio → Performance → Clock → Media without Network;
    - leaving a single zone (`right_bottom`) from the UI: removing the last one is prevented while hot zones are enabled; the saved sidecar reflects `zones = ["right_bottom"]`;
    - enabling hot zones from Settings in classic mode saves `enabled = true` and closing with × hides the overlay;
    - **language:** with Windows in Spanish, `auto` resolves to Spanish (drawer "Configuración", zone labels "Superior izq."…); clicking *English* in Settings switches the whole UI instantly (drawer "Settings", "Start with Windows", "HOT ZONES (SCREEN EDGES)", "1. Network"…) and saves `language = "en"`; with `language = "en"` in the config the English UI was verified end to end (box titles NETWORK / PERFORMANCE / AUDIO / CLOCK / MEDIA, "Week 52", "Sunday", "December 27, 2026", "Copy IP", "Gateway"); the native context menu is translated too;
    - **start with Windows:** toggling it on writes `Run\traypop = "<ruta>\traypop.exe"` (verified for the debug exe and for the installed exe in `%LOCALAPPDATA%\Programs\traypop`), toggling it off deletes the value; uninstalling removes it as well;
  - **Context menu and classic mode:**
    - *Configure panel…* opens Settings (classic bar → drawer → *Back* → Dashboard → × → classic bar); it also opens Settings from a drawer opened by a zone;
    - the `WM_NCACTIVATE` subclass removes the classic title bar strip Windows painted over the app while the native menu was open (verified with before/after captures in classic and hot zone modes);
  - **Installer and name `traypop` (0.1.0 → 0.1.1 → 0.2.0):**
    - silent install of the release installer (`/VERYSILENT`): exit code 0; installs `traypop.exe` (ProductName `traypop`, version 0.2.0), `config.example.toml`, `README.md`, `LICENSE`, `LEEME.txt`, `unins000.exe/.dat` into `%LOCALAPPDATA%\Programs\traypop`; creates `traypop.lnk` in the user's Start Menu and the `traypop 0.2.0` entry (Publisher `roninwuajkja`) in `HKCU\...\Uninstall`; no UAC; in-place upgrade 0.1.0 → 0.1.1 → 0.2.0 verified (file and *Apps & Features* version); installer UI available in English and Spanish;
    - `traypop.exe --version` prints `traypop 0.2.0` and `--help` lists usage (both exit 0 without creating settings or a window); the portable ZIP's `traypop.exe` reports the same version;
    - silent uninstall (`unins000.exe /VERYSILENT`): removes the install folder, the Start Menu shortcut, the uninstall key, `%APPDATA%\traypop` and the autostart value;
  - **GitHub publication:**
    - public repository [roninwuajkja/traypop](https://github.com/roninwuajkja/traypop) with CI (`ci.yml`: fmt, clippy and unit tests on `windows-latest`) and `release.yml` (tests, `cargo build --release --locked`, Inno Setup, portable ZIP, attestation with `actions/attest-build-provenance@v4` and `gh release create`);
    - releases [v0.1.0](https://github.com/roninwuajkja/traypop/releases/tag/v0.1.0), [v0.1.1](https://github.com/roninwuajkja/traypop/releases/tag/v0.1.1), [v0.2.0](https://github.com/roninwuajkja/traypop/releases/tag/v0.2.0), [v0.3.0](https://github.com/roninwuajkja/traypop/releases/tag/v0.3.0) and [v0.3.1](https://github.com/roninwuajkja/traypop/releases/tag/v0.3.1) (latest): installer, portable ZIP and their `.sha256`;
    - v0.3.1 assets (published 2026-12-27 05:07:44 UTC): installer `f89a50ea…61e2a82` (4 061 153 bytes), portable ZIP `17ea2077…7cd889` (2 630 147 bytes; contains `traypop.exe` 5 794 304 bytes and `traypop.ico`); downloaded hashes match the `.sha256` files and `gh attestation verify` exits 0 for both files;
    - v0.3.0 assets (published 2026-12-27 04:43:51 UTC): installer `636b134f…d6df3a9` (4 060 962 bytes), portable ZIP `eef6fab3…be80a2e` (2 628 696 bytes; contains `traypop.exe` 5 794 816 bytes and `traypop.ico`); downloaded hashes match the `.sha256` files and `gh attestation verify` exits 0 for both files;
    - v0.2.0 assets: installer `717835aa…524f42` (4 024 437 bytes), portable ZIP `95c28c5f…c922a50` (2 546 806 bytes); hashes checked after download and `gh attestation verify` OK for both files;
  - **Rustyard ([PR #662](https://github.com/rustyardorg/rustyard/pull/662)):**
    - v0.1.0 check: Provenance ✅, Source commit ✅, Dependencies ✅, Red flags ✅, Publisher ➖ (account younger than 90 days), Build match ➖, VirusTotal ❌ (APEX, Cylance and DeepInstinct flagged the Inno Setup `.exe`: 3 of 63 engines; the limit is 2);
    - v0.1.1 switched the manifest to the portable ZIP (`type = "zip"`, `asset_pattern = "traypop-*-windows-x86_64-portable.zip"`): **VirusTotal ✅ 0 of 64 engines**, Provenance ✅, Source commit ✅, Dependencies ✅, Red flags ✅, Build match ✅ (40 crates in the ZIP found in `Cargo.lock`), Publisher ➖, Sandbox ➖ (no Linux binary); Source review pending on a maintainer, PR label `waiting on maintainer`, no failures. Once merged it will be listed at `https://rustyard.store/apps/traypop/`;
  - **Earlier tests kept:** full classic bar with network, telemetry, audio, clock and SMTC media; wheel/mute/drag and external volume changes reflected by the worker; mixer with real output/input devices and sessions (`brave.exe`, `Mystify.exe`, etc.); network panel with IP/gateway and **Copy IP** checked in the clipboard; performance panel with CPU/RAM/GPU/VRAM and top 5 processes plus ending a test process; calendar navigation to January 2027 and back with *Today*; real SMTC pause/resume; profiles for volume (55 % / 30 %), output (G733 ↔ Realtek Digital Output) and refresh rate (360 Hz ↔ 120 Hz); fullscreen mode; live reload, invalid config, `hide_tray` + clean exit, Ctrl+C and earlier context menu and tray-hiding tests.

## Roadmap

- Multi-monitor (`monitor = N`) for anchoring, hot zones and the drawer; single instance via a named mutex.
- Custom zones (position/length) and a visual editor; drag-and-drop box reordering; *Reset settings* / delete sidecar from the UI.
- Lower hot zone polling cost (adaptive pause when the mouse is idle) and validate the drawer on small screens / high DPI (scrolling with overflowing content).
- Optional GPU temperature (NVML/ADL) and process metric selection (CPU/RAM/IO).
- Scrolling in the classic mixer and network panels for long lists.
- Fullscreen mode selector (resolution + refresh rate) in profiles.
- Optional global hotkeys for profiles and to open Settings.
- Replace the rendering layer with Win32 + Direct2D to reach < 15 MB RAM.

## License

[MIT](LICENSE) © 2026 roninwuajkja. Source code at [github.com/roninwuajkja/traypop](https://github.com/roninwuajkja/traypop).
