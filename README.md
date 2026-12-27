<p align="center">
  <img src="assets/icon.png" width="84" alt="">
</p>
<h1 align="center">TrayPop</h1>
<p align="center">Audio, red y rendimiento al acercar el puntero a un borde de Windows 11.</p>
<p align="center">
  <a href="https://github.com/roninwuajkja/traypop/releases/latest"><strong>Descargar para Windows x64</strong></a> ·
  <a href="#primeros-pasos">Primeros pasos</a> ·
  <a href="config.example.toml">Configuración</a> ·
  <a href="https://github.com/roninwuajkja/traypop/issues">Informar de un problema</a>
</p>

<p align="center">
  <img src="docs/screenshots/dashboard.png" alt="Panel con las tarjetas de TrayPop" width="320">
  <img src="docs/screenshots/card-telemetry.png" alt="Detalle de rendimiento y procesos" width="320">
</p>

TrayPop es un panel de escritorio escrito en Rust para Windows 11. Se abre desde los bordes superior y laterales y se cierra cuando retiras el puntero. También puedes fijarlo o usar la barra clásica. La interfaz está disponible en español e inglés.

## Instalación

Elige un archivo de la [última versión](https://github.com/roninwuajkja/traypop/releases/latest).

| Descarga | Cómo usarla |
| --- | --- |
| **Instalador** · `-setup.exe` | Instala para tu usuario sin permisos de administrador. Elige los bordes activos y, si quieres, crea un acceso directo. |
| **Portable** · `-portable.zip` | Extrae la carpeta y ejecuta `traypop.exe`. La configuración predeterminada también se guarda en AppData. |

Para actualizar, cierra TrayPop desde su menú contextual y ejecuta el nuevo instalador. Los perfiles y ajustes se conservan al actualizar y al desinstalar desde la versión 0.4.0.

## Primeros pasos

1. **Abre el panel** acercando el puntero al borde superior, izquierdo o derecho. Por defecto, TrayPop arranca oculto.
2. **Haz doble clic en una tarjeta** para abrir los controles detallados. Usa la chincheta si quieres dejar el panel abierto.
3. **Abre Ajustes** desde la cabecera para cambiar idioma, inicio con Windows, animación, tarjetas o zonas activas.
4. **Haz clic derecho** en el panel para recargar la configuración, abrir el archivo TOML o salir.

### Bandeja del sistema

En **Ajustes → Bandeja del sistema** tienes dos opciones.

- **TrayPop + Windows** mantiene la bandeja original. Es el ajuste predeterminado.
- **Solo TrayPop** oculta el área derecha que contiene red, volumen, reloj, fecha e iconos de notificación. Inicio, búsqueda y aplicaciones permanecen disponibles. Vuelve a la primera opción o sal de TrayPop para restaurarla.

> En Windows 11, TrayPop recorta el área de notificación como un bloque. Puede verse el escritorio en ese espacio. Los widgets de terceros situados fuera de la bandeja permanecen visibles. Si no se detecta una bandeja derecha compatible, la barra queda intacta.

## Tarjetas

| Tarjeta | Funciones |
| --- | --- |
| Audio | Volumen, dispositivos y mezclador por aplicación |
| Red | Conexión activa, velocidad de subida y descarga |
| Rendimiento | CPU, RAM, GPU, memoria de vídeo y procesos |
| Reloj | Hora, fecha y calendario |
| Multimedia | Sesión activa y controles de reproducción |
| Perfiles | Combinaciones de audio y ajustes de pantalla |

La información de GPU depende de los contadores disponibles en Windows. Los controles multimedia requieren una aplicación compatible con las sesiones multimedia del sistema.

### Barra clásica

Desactiva las zonas sensibles en Ajustes para mantener los módulos a la vista.

![Barra clásica de TrayPop](docs/screenshots/classic-bar.png)

## Configuración

TrayPop observa los cambios de `%APPDATA%\traypop\config.toml`. Las preferencias guardadas desde la interfaz tienen prioridad y se escriben por separado en `config.ui.toml`. Consulta la [plantilla comentada](config.example.toml) para personalizar colores, tipografía, intervalos y perfiles.

Para probar una configuración independiente desde PowerShell, ejecuta `.\traypop.exe --config .\prueba.toml`.

## Rendimiento

Con el panel cerrado en modo zonas, los servicios de audio, red, multimedia y telemetría esperan órdenes sin consultar periódicamente el sistema. El detector de bordes permanece activo. Al abrir el panel se solicita una lectura nueva. La barra clásica mantiene las consultas mientras se muestra.

## Desarrollo

Necesitas Rust 1.95 o posterior, las herramientas de compilación de Visual Studio para C++ y el SDK de Windows. El empaquetado requiere Inno Setup 6.

```powershell
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo run --release --locked
```

Para generar el instalador, el ZIP y las sumas SHA-256 en `dist\`, ejecuta `.\scripts\build-installer.ps1`.

[Arquitectura](docs/ARQUITECTURA.md) · [Licencia MIT](LICENSE)
