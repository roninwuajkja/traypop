<div align="center">
  <img src="assets/icon.png" width="88" height="88" alt="">
  <h1>traypop</h1>
  <p>A Windows 11 panel for audio, network activity, system performance and media controls.<br>
  Move your pointer to a screen edge to open it. Move away to close it.</p>

  <a href="https://github.com/roninwuajkja/traypop/actions/workflows/ci.yml"><img src="https://github.com/roninwuajkja/traypop/actions/workflows/ci.yml/badge.svg?branch=main" alt="Windows CI"></a>
  <a href="https://github.com/roninwuajkja/traypop/releases/latest"><img src="https://img.shields.io/github/v/release/roninwuajkja/traypop?color=21877b&amp;label=release" alt="Latest release"></a>
  <a href="https://github.com/roninwuajkja/traypop/releases"><img src="https://img.shields.io/github/downloads/roninwuajkja/traypop/total?color=21877b" alt="Total downloads"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-b75229?logo=rust" alt="Rust 1.95 or newer"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-526577" alt="MIT license"></a>

  <p>
    <a href="https://github.com/roninwuajkja/traypop/releases/latest"><strong>Download for Windows 11 x64</strong></a> ·
    <a href="#quick-start">Quick start</a> ·
    <a href="#configuration">Configuration</a> ·
    <a href="#build-from-source">Build from source</a>
  </p>
</div>

<p align="center">
  <img src="docs/screenshots/dashboard.png" width="310" alt="The edge panel with network, performance, audio and clock cards">
  &nbsp;
  <img src="docs/screenshots/card-telemetry.png" width="310" alt="Performance details showing system metrics and busy processes">
</p>

> [!IMPORTANT]
> **On `main` since v0.4.0** · Only traypop now keeps the full taskbar background, and opening the app again leaves the existing instance running. The v0.4.0 downloads still use the old taskbar crop and allow duplicate instances. [Build from source](#build-from-source) to use both fixes.

## Quick start

1. Choose a file from [Releases](https://github.com/roninwuajkja/traypop/releases/latest). Run the **setup executable** for a per-user installation, or extract the **portable ZIP** and launch `traypop.exe`.
2. Move your pointer to the **top, left or right edge** of the screen. The panel starts hidden by default.
3. Open **Settings** from the header to choose active edges, reorder cards, switch between English and Spanish, or start traypop with Windows.

| Action | Gesture |
| --- | --- |
| Keep the panel open | Select the pin in the header |
| Open card details | Double-click a card |
| Adjust the volume | Scroll over the volume control |
| Mute or unmute | Middle-click the volume control |
| Reload settings, open the config file or quit | Right-click the panel |

### What you can control

- **Audio and media** · Switch output devices, adjust individual apps in the mixer and control playback through Windows media sessions.
- **Network and performance** · Check transfer rates, inspect CPU and memory use, and see which processes are busiest. GPU and video memory readings depend on the counters exposed by Windows.
- **Clock and profiles** · Open the calendar or apply a saved combination of audio and display settings.

When the edge panel closes, the audio, network, media and performance workers wait for commands. Opening the panel requests fresh readings.

### Classic bar

Turn off hot zones in Settings to keep your selected modules visible. The classic bar continues updating while it is on screen.

<p align="center"><img src="docs/screenshots/classic-bar.png" alt="Compact horizontal bar with system readings and controls"></p>

### Windows taskbar

Under **Settings → System tray**, choose how traypop works alongside Windows.

| Mode | What stays visible |
| --- | --- |
| **traypop + Windows** · default | The complete Windows taskbar and notification area |
| **Only traypop** | Start, search, app buttons, the overflow arrow, third-party icons and the taskbar background |

Only traypop visually covers network, volume and the clock with its date. Windows keeps the original layout, so the space remains reserved. Switch back or quit traypop to reveal the controls.

The masks use Windows UI Automation labels in English or Spanish. Unrecognized controls remain visible. With translucent taskbars, the sampled background color can differ slightly from its surroundings.

## Configuration

Both the installed and portable editions use `%APPDATA%\traypop\` by default.

| File | Purpose |
| --- | --- |
| [`config.toml`](config.example.toml) | Main configuration, including themes, animation, refresh intervals and profiles. Changes reload automatically. |
| `config.ui.toml` | Preferences saved by the interface. These take precedence over matching settings in the main file. |

To try a separate configuration, quit the running instance and launch traypop from PowerShell with a different file.

```powershell
.\traypop.exe --config .\work.toml
```

The corresponding UI preferences live in `work.ui.toml`. Closing the panel leaves traypop running. Use **Quit** in the right-click menu before switching configurations.

## Build from source

Use Windows 11 x64 with Rust 1.95 or later, the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
git clone https://github.com/roninwuajkja/traypop.git
cd traypop
cargo build --release --locked
.\target\release\traypop.exe
```

<details>
<summary><strong>Run checks and package a build</strong></summary>

```powershell
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

Install Inno Setup 6 with English and Spanish language files, then run the packaging script.

```powershell
.\scripts\build-installer.ps1
```

The script writes the installer, portable ZIP and SHA-256 checksums to `dist\`.

</details>

## Support

[Report a bug](https://github.com/roninwuajkja/traypop/issues/new) with your traypop version, Windows build and steps to reproduce it. For taskbar issues, include the display language, scaling percentage and whether auto-hide is enabled.

[Architecture guide (Spanish)](docs/ARQUITECTURA.md) · [Example configuration](config.example.toml) · [MIT license](LICENSE)
