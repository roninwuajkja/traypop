## traypop v{{VERSION}}

Panel desplegable para los bordes de Windows 11: al pasar el ratón por el borde superior, izquierdo o derecho se abre un panel animado con red, rendimiento, audio, reloj, multimedia y perfiles; al retirar el ratón se cierra solo. Incluye ajustes integrados y un modo de barra clásica.

### Archivos de esta release

| Archivo | Qué es |
|---|---|
| `traypop-{{VERSION}}-windows-x86_64-setup.exe` | **Instalador** (Inno Setup): instala por usuario en `%LOCALAPPDATA%\Programs\traypop`, sin administrador |
| `traypop-{{VERSION}}-windows-x86_64-setup.exe.sha256` | SHA-256 del instalador |
| `traypop-{{VERSION}}-windows-x86_64-portable.zip` | **Versión portable**: descomprime `traypop.exe` donde quieras y ejecútalo |
| `traypop-{{VERSION}}-windows-x86_64-portable.zip.sha256` | SHA-256 del ZIP portable |

### Instalación

1. Descarga `traypop-{{VERSION}}-windows-x86_64-setup.exe` y ejecútalo.
   - Instalación por usuario (no pide administrador), con acceso directo en el menú Inicio y entrada en *Aplicaciones instaladas*.
   - Opcionalmente puedes marcar inicio automático con Windows y acceso directo en el escritorio.
   - Instalación silenciosa: `traypop-{{VERSION}}-windows-x86_64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`
2. O usa la versión portable: descomprime `traypop-{{VERSION}}-windows-x86_64-portable.zip` y ejecuta `traypop.exe`. Guarda la configuración en `%APPDATA%\traypop\config.toml` igualmente.
3. Tras arrancar, traypop queda **oculto**: pasa el ratón por el borde superior, izquierdo o derecho de la pantalla para abrir el panel. El botón de sliders de la cabecera abre los ajustes.

### Verificación

- Cada archivo tiene su `.sha256`. Compruébalo con:

  ```powershell
  Get-FileHash .\traypop-{{VERSION}}-windows-x86_64-setup.exe -Algorithm SHA256
  Get-FileHash .\traypop-{{VERSION}}-windows-x86_64-portable.zip -Algorithm SHA256
  ```

- Los archivos se compilan en GitHub Actions a partir de este tag y su procedencia queda atestiguada con `actions/attest-build-provenance`:

  ```powershell
  gh attestation verify traypop-{{VERSION}}-windows-x86_64-setup.exe --repo roninwuajkja/traypop
  gh attestation verify traypop-{{VERSION}}-windows-x86_64-portable.zip --repo roninwuajkja/traypop
  ```

- El ejecutable no está firmado con un certificado de código: Windows SmartScreen puede mostrar un aviso la primera vez (*Más información → Ejecutar de todas formas*).

### Desinstalar

*Configuración → Aplicaciones → Aplicaciones instaladas → traypop → Desinstalar* (o `unins000.exe` en la carpeta de instalación). También elimina `%APPDATA%\traypop`. La versión portable se borra eliminando su carpeta y, si quieres, `%APPDATA%\traypop`.

Licencia MIT · Código fuente e instrucciones en https://github.com/roninwuajkja/traypop
