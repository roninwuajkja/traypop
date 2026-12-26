## traypop v{{VERSION}}

Panel desplegable para los bordes de Windows 11: al pasar el ratón por el borde superior, izquierdo o derecho se abre un panel animado con red, rendimiento, audio, reloj, multimedia y perfiles; al retirar el ratón se cierra solo. Incluye ajustes integrados y un modo de barra clásica.

### Instalación

1. Descarga `traypop-{{VERSION}}-windows-x86_64-setup.exe` y ejecútalo.
   - Instalación **por usuario** en `%LOCALAPPDATA%\Programs\traypop` (no pide administrador), con acceso directo en el menú Inicio y entrada en *Aplicaciones instaladas*.
   - Opcionalmente puedes marcar inicio automático con Windows y acceso directo en el escritorio.
2. Instalación silenciosa: `traypop-{{VERSION}}-windows-x86_64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`
3. Tras instalar, traypop arranca **oculto**: pasa el ratón por el borde superior, izquierdo o derecho de la pantalla para abrir el panel. El botón de sliders de la cabecera abre los ajustes.

### Verificación

- `traypop-{{VERSION}}-windows-x86_64-setup.exe.sha256` contiene el SHA-256 del instalador. Compruébalo con:

  ```powershell
  Get-FileHash .\traypop-{{VERSION}}-windows-x86_64-setup.exe -Algorithm SHA256
  ```

- El instalador se compila en GitHub Actions a partir de este tag y su procedencia queda atestiguada con `actions/attest-build-provenance` (puedes verificarla con `gh attestation verify traypop-{{VERSION}}-windows-x86_64-setup.exe --repo roninwuajkja/traypop`).
- El ejecutable no está firmado con un certificado de código: Windows SmartScreen puede mostrar un aviso la primera vez (*Más información → Ejecutar de todas formas*).

### Desinstalar

*Configuración → Aplicaciones → Aplicaciones instaladas → traypop → Desinstalar* (o `unins000.exe` en la carpeta de instalación). También elimina `%APPDATA%\traypop`.

Licencia MIT · Código fuente e instrucciones en https://github.com/roninwuajkja/traypop
