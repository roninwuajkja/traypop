## traypop v{{VERSION}}

A slide-out panel for the edges of Windows 11: move the mouse to the top, left or right screen edge and a panel opens next to that zone with network, performance, audio, clock, media and profile boxes; it closes by itself when the mouse leaves. Built-in Settings, per-box detail screens, an optional classic always-visible bar and an *Only traypop* mode are included.

### What's new in {{VERSION}}

- **Fixed *Only traypop* (critical visual fix):** it no longer clips the system-tray area of the taskbar (which left the taskbar cut in half, third-party tray widgets like battery strips floating on the stub and the desktop/browser showing through on the right). *Only traypop* now hides the **whole Windows taskbar** cleanly — Start, search, app buttons and the system tray (network, volume, clock/date, tray icons) — while traypop runs, so nothing of the bar or tray remains on screen. The taskbar comes back when traypop exits or when you switch back to *traypop + Windows taskbar*.
- Settings → **Windows taskbar** replaces the old System tray section and labels the options *traypop + Windows taskbar* / *Only traypop* with an explanatory note.
- The installer guide and `LEEME.txt` use the new wording; the legacy `[window] hide_tray = true` uses the same clean whole-taskbar hide.
- Reliability: the hidden state is marked on the taskbar windows, so it is restored on normal exit, *Quit*, panic, Ctrl+C, switching back to *traypop + Windows taskbar*, and on the next launch after a forced kill; a 1-second watchdog re-hides the taskbar if Explorer re-shows or recreates it.

### Also included from 0.3.0

- **Double-click any box** to open its own screen with more information and options:
  - **Network:** this connection, all active adapters with live traffic, Copy IP, and a toggle to hide the IP/gateway line in the box.
  - **Performance:** pick which metrics appear in the box (CPU / RAM / GPU / VRAM), large 2×2 cards and the busiest processes with an end-process button.
  - **Audio:** master volume, output/input device picker and the full per-app mixer.
  - **Clock & date:** 24 h / 12 h format presets (with optional seconds), show-date and ISO-week toggles, and a full monthly calendar.
  - **Media:** large previous / play-pause / next controls and a "show the box while paused" toggle.
  - **Profiles:** all configured profiles with one-click apply, or a short guide with a `[[profiles]]` example when none exist.
- **Profiles box fixed:** it now always shows up in the order you set (with a hint on how to add profiles when there are none).
- **Settings → Info boxes:** **Reset order** button; the default order is previewed and waits for **Confirm** (or **Cancel**).
- **Installer guide:** a new wizard page asks where traypop should appear (any of the six screen edges, or the classic bar) and whether the Windows taskbar stays or *Only traypop* hides it; the choice is saved even if you never open the app after installing, and the page is skipped when you already have UI settings.
- **Installer branding:** traypop icon in the setup wizard (large side image + small corner icon), setup/uninstaller/app icons, bilingual English/Spanish wizard.
- **Smoother fade:** the crossfade from the dark panel to the acrylic background is gradual (no abrupt jump at the end of the opening / start of the closing).

### Files in this release

| File | What it is |
|---|---|
| `traypop-{{VERSION}}-windows-x86_64-portable.zip` | **Portable ZIP** (used by Rustyard): `traypop.exe`, `traypop.ico`, README, LICENSE and the commented config template |
| `traypop-{{VERSION}}-windows-x86_64-portable.zip.sha256` | SHA-256 of the portable ZIP |
| `traypop-{{VERSION}}-windows-x86_64-setup.exe` | **Installer** (Inno Setup, English/Spanish): per-user install into `%LOCALAPPDATA%\Programs\traypop`, no administrator required |
| `traypop-{{VERSION}}-windows-x86_64-setup.exe.sha256` | SHA-256 of the installer |

### Install

1. Download `traypop-{{VERSION}}-windows-x86_64-setup.exe` and run it.
   - Pick where the panel should appear (top/left/right edge halves, classic bar) and whether the Windows taskbar stays or *Only traypop* in the "Where should traypop appear?" page.
   - Per-user install (no UAC), Start Menu shortcut and an entry in *Apps & Features*.
   - Optional desktop shortcut. "Start with Windows" is a toggle in the app's Settings.
   - Silent install: `traypop-{{VERSION}}-windows-x86_64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`
2. Or use the portable ZIP: unzip `traypop-{{VERSION}}-windows-x86_64-portable.zip` and run `traypop.exe`. Settings are stored in `%APPDATA%\traypop\config.toml` either way.
3. After starting, traypop stays **hidden**: move the mouse to a chosen edge to open the panel, double-click a box for its options, use the pin to keep it open and the sliders button for Settings. In *Only traypop* mode the Windows taskbar (and its system tray) is hidden while traypop runs; switch back in Settings → Windows taskbar or quit traypop to restore it.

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
