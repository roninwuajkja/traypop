## traypop v{{VERSION}}

A slide-out panel for the edges of Windows 11: move the mouse to the top, left or right screen edge and a panel opens next to that zone with network, performance, audio, clock, media and profile boxes; it closes by itself when the mouse leaves. Built-in settings, per-box detail screens and an optional classic always-visible bar are included.

### What's new in {{VERSION}}

- **Double-click any box** to open its own screen with more information and options:
  - **Network:** this connection, all active adapters with live traffic, Copy IP, and a toggle to hide the IP/gateway line in the box.
  - **Performance:** pick which metrics appear in the box (CPU / RAM / GPU / VRAM), large 2×2 cards and the busiest processes with an end-process button.
  - **Audio:** master volume, output/input device picker and the full per-app mixer.
  - **Clock & date:** 24 h / 12 h format presets (with optional seconds), show-date and ISO-week toggles, and a full monthly calendar.
  - **Media:** large previous / play-pause / next controls and a "show the box while paused" toggle.
  - **Profiles:** all configured profiles with one-click apply, or a short guide with a `[[profiles]]` example when none exist.
- **Profiles box fixed:** it now always shows up in the order you set (with a hint on how to add profiles when there are none).
- **Settings → Info boxes:** new **Reset order** button; the default order is previewed and waits for **Confirm** (or **Cancel**).
- **Installer guide:** a new wizard page asks where traypop should appear (any of the six screen edges, or the classic always-visible bar) and whether the Windows system tray stays (*traypop + Windows tray*) or disappears while traypop runs (*Only traypop*); the choice is saved even if you never open the app after installing, and the page is skipped when you already have UI settings.
- **Only traypop (system tray mode):** in **Settings → System tray** pick *traypop + Windows tray* (default) or *Only traypop* to hide the Windows system tray (network, volume, clock/date and tray icons) while traypop is open; the Start button, search and app buttons stay and the tray is restored when traypop exits or you switch back. Works on Windows 11 25H2, where the tray is XAML content (the taskbar window region is clipped instead of relying on `TrayNotifyWnd` visibility).
- **Installer branding:** traypop icon in the setup wizard (large side image + small corner icon), setup/uninstaller/app icons, bilingual English/Spanish wizard.
- **Smoother fade:** the crossfade from the dark panel to the acrylic background is now gradual (no abrupt jump at the end of the opening / start of the closing).
- **Legacy `[window] hide_tray` fixed:** it now uses the same taskbar clip, so hiding the tray for the classic bar also works on current Windows 11 builds.

### Files in this release

| File | What it is |
|---|---|
| `traypop-{{VERSION}}-windows-x86_64-portable.zip` | **Portable ZIP** (used by Rustyard): `traypop.exe`, `traypop.ico`, README, LICENSE and the commented config template |
| `traypop-{{VERSION}}-windows-x86_64-portable.zip.sha256` | SHA-256 of the portable ZIP |
| `traypop-{{VERSION}}-windows-x86_64-setup.exe` | **Installer** (Inno Setup, English/Spanish): per-user install into `%LOCALAPPDATA%\Programs\traypop`, no administrator required |
| `traypop-{{VERSION}}-windows-x86_64-setup.exe.sha256` | SHA-256 of the installer |

### Install

1. Download `traypop-{{VERSION}}-windows-x86_64-setup.exe` and run it.
   - Pick where the panel should appear (top/left/right edge halves, or the classic bar) and whether the Windows tray stays or you want *Only traypop*, in the "Where should traypop appear?" page.
   - Per-user install (no UAC), Start Menu shortcut and an entry in *Apps & Features*.
   - Optional desktop shortcut. "Start with Windows" is a toggle in the app's Settings.
   - Silent install: `traypop-{{VERSION}}-windows-x86_64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`
2. Or use the portable ZIP: unzip `traypop-{{VERSION}}-windows-x86_64-portable.zip` and run `traypop.exe`. Settings are stored in `%APPDATA%\traypop\config.toml` either way.
3. After starting, traypop stays **hidden**: move the mouse to a chosen edge to open the panel, double-click a box for its options, use the pin to keep it open and the sliders button for Settings.

### Verify

- Each file has a `.sha256` next to it:

  ```powershell
  Get-FileHash .\traypop-{{VERSION}}-windows-x86_64-portable.zip -Algorithm SHA256
  Get-FileHash .\traypop-{{VERSION}}-windows-x86_64-setup.exe -Algorithm SHA256
  ```

- Files are built in GitHub Actions from this tag and attested with `actions/attest-build-provenance`:

  ```powershell
  gh attestation verify traypop-{{VERSION}}-windows-x86_64-portable.zip --repo roninwuajkja/traypop
  gh attestation verify traypop-{{VERSION}}-windows-x86_64-setup.exe --repo roninwuajkja/traypop
  ```

- The executable is not code-signed: Windows SmartScreen may warn the first time (*More info → Run anyway*).

### Uninstall

*Settings → Apps → Installed apps → traypop → Uninstall* (or `unins000.exe` in the install folder). It also removes the autostart entry and `%APPDATA%\traypop`. For the portable ZIP, delete its folder and, if you want, `%APPDATA%\traypop`.

MIT license · Source and docs: https://github.com/roninwuajkja/traypop
