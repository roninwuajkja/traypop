## traypop v{{VERSION}}

A slide-out panel for the edges of Windows 11: move the mouse to the top, left or right screen edge and a panel opens next to that zone with network, performance, audio, clock, media and profile boxes; it closes by itself when the mouse leaves. Built-in settings and an optional classic always-visible bar are included.

### What's new in {{VERSION}}

- **Pin button**: keep the panel open when the mouse leaves (saved in `config.ui.toml`).
- **Smoother animations**: frames are now paced by the display's vsync and window moves are only sent when the position actually changes.
- **Interface language**: Spanish and English, following the Windows display language by default (`[ui] language = "auto"`, or force `es` / `en` in Settings).
- **Start with Windows**: toggle in Settings (per-user `HKCU\...\Run` entry, also works for the portable ZIP; removed on uninstall).
- README rewritten in English; configuration template comments in English.

### Files in this release

| File | What it is |
|---|---|
| `traypop-{{VERSION}}-windows-x86_64-portable.zip` | **Portable ZIP** (used by Rustyard): `traypop.exe`, README, LICENSE and the commented config template |
| `traypop-{{VERSION}}-windows-x86_64-portable.zip.sha256` | SHA-256 of the portable ZIP |
| `traypop-{{VERSION}}-windows-x86_64-setup.exe` | **Installer** (Inno Setup, English/Spanish): per-user install into `%LOCALAPPDATA%\Programs\traypop`, no administrator required |
| `traypop-{{VERSION}}-windows-x86_64-setup.exe.sha256` | SHA-256 of the installer |

### Install

1. Download `traypop-{{VERSION}}-windows-x86_64-setup.exe` and run it.
   - Per-user install (no UAC), Start Menu shortcut and an entry in *Apps & Features*.
   - Optional desktop shortcut. "Start with Windows" is a toggle in the app's Settings.
   - Silent install: `traypop-{{VERSION}}-windows-x86_64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`
2. Or use the portable ZIP: unzip `traypop-{{VERSION}}-windows-x86_64-portable.zip` and run `traypop.exe`. Settings are stored in `%APPDATA%\traypop\config.toml` either way.
3. After starting, traypop stays **hidden**: move the mouse to the top, left or right screen edge to open the panel. The header has the pin button (keep open), the sliders button (Settings) and the close button.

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
