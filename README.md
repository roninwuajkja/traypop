# traypop

[![Release](https://img.shields.io/github/v/release/roninwuajkja/traypop?color=4CC2FF)](https://github.com/roninwuajkja/traypop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rustyard](https://img.shields.io/badge/Rustyard-en%20revisi%C3%B3n-4CC2FF)](https://github.com/rustyardorg/rustyard/pull/662)

**Panel desplegable para los bordes de Windows 11**, escrito en Rust (edición 2024, `eframe`/egui + Win32; sin Electron, WebView2 ni Tauri): al pasar el ratón por el borde superior, izquierdo o derecho de la pantalla se abre junto a esa zona un panel animado con **red, rendimiento, audio, reloj, multimedia y perfiles**; al retirar el ratón se cierra solo. Incluye ajustes integrados (zonas, animación y “boxs” de información) y un modo de **barra clásica** con mezclador por aplicación, calendario, top de procesos y perfiles de audio + pantalla. Todo dentro de una única ventana sin bordes, con configuración TOML en caliente.

<p align="center">
  <img src="docs/screenshots/dashboard.png" alt="Panel principal de traypop" width="320">
  &nbsp;
  <img src="docs/screenshots/settings.png" alt="Pantalla de ajustes de traypop" width="320">
</p>
<p align="center"><sub>Capturas con el tema oscuro por defecto, panel opaco para la documentación (con <code>acrylic = true</code> el fondo es translúcido y se muestra el acrílico de Windows).</sub></p>

> **Estado:** funcionalidades de las secciones 1–3 del brief y la ampliación de **hot zones + panel desplegable + ajustes** implementadas y probadas en Windows 11 Pro (build 26200), salvo los matices indicados en [Limitaciones y notas honestas](#limitaciones-y-notas-honestas) (p. ej. la temperatura de GPU no se lee; se muestran uso de GPU y VRAM).

---

## Instalación

**Instalador (recomendado):** descarga `traypop-<versión>-windows-x86_64-setup.exe` desde [Releases](https://github.com/roninwuajkja/traypop/releases/latest) y ejecútalo.

- Instala **por usuario** en `%LOCALAPPDATA%\Programs\traypop` (no pide administrador), crea el acceso directo en el menú Inicio y una entrada en *Aplicaciones instaladas*; opcionalmente puede añadir inicio automático con Windows y acceso directo en el escritorio.
- **Instalación silenciosa:** `traypop-0.1.1-windows-x86_64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`
- **Versión portable:** `traypop-0.1.1-windows-x86_64-portable.zip` contiene `traypop.exe`, `README.md`, `LICENSE` y `config.example.toml`; descomprímela y ejecuta `traypop.exe` sin instalar nada.
- **Desinstalar:** *Configuración → Aplicaciones → Aplicaciones instaladas → traypop* (o `unins000.exe` en la carpeta de instalación). Elimina también `%APPDATA%\traypop`.
- Cada release incluye instalador, ZIP portable y los `.sha256` de ambos; los archivos se compilan y publican con GitHub Actions y atestación de procedencia (`actions/attest-build-provenance`).
- El ejecutable no está firmado con un certificado de código: SmartScreen puede avisar la primera vez (*Más información → Ejecutar de todas formas*).
- Ficha en [Rustyard](https://rustyard.store/): propuesta enviada en [rustyardorg/rustyard#662](https://github.com/rustyardorg/rustyard/pull/662); el catálogo la publica en `https://rustyard.store/apps/traypop/` cuando los mantenedores la aceptan. El catálogo instala la versión portable (ZIP); el instalador Inno Setup queda para descarga directa.

¿Prefieres compilarlo tú? Consulta [Compilar y ejecutar desde el código](#compilar-y-ejecutar-desde-el-código).

---

## Funcionalidades

### Zonas sensibles, panel desplegable y ajustes (modo por defecto)

- **Seis zonas sensibles** en los bordes del área de trabajo primaria, según el croquis:
  - borde **superior**: mitad izquierda (`top_left`) y mitad derecha (`top_right`), sin invadir las esquinas (margen de 10 px lógicos) ni el centro (hueco de 14 px);
  - borde **izquierdo**: mitad superior (`left_top`) y mitad inferior (`left_bottom`);
  - borde **derecho**: mitad superior (`right_top`) y mitad inferior (`right_bottom`);
  - el borde inferior (barra de tareas) no tiene zonas.
- **Detección por sondeo ligero**: un hilo propio consulta `GetCursorPos` cada 25 ms y sólo emite evento al pasar de “fuera” a “dentro” de una zona; no crea ventanas, no instala hooks ni intercepta clics. `open_delay_ms` (80 ms por defecto) evita aperturas por roces.
- **Panel único (“drawer”)** en el mismo `HWND` de eframe, sin ventanas extra: se ancla a la esquina de la zona activada (`superior izq.`, `superior der.`, `izquierda arriba/abajo` → esquina izquierda, `derecha arriba/abajo` → esquina derecha) y se redimensiona según su contenido.
- **Animación de apertura y cierre** (activable, `duration_ms`, estilo `slide` / `fade` / `slide_fade` y curva `linear` / `ease_out_cubic` / `ease_in_out_cubic` / `ease_out_back`). El deslizamiento entra desde el borde correspondiente y el fundido usa la opacidad global de egui; el acrílico nativo se muestra al completar la apertura.
- **Cierre automático**: si el panel se abrió por una zona y está en la vista principal, se cierra con animación tras `close_delay_ms` (300 ms) con el ratón fuera del rectángulo real del panel y de todas las zonas. Si el ratón vuelve durante el cierre automático, se cancela; la X siempre cierra. La pantalla de **Ajustes nunca se auto-cierra**.
- **Boxs de información** (mismo orden y visibilidad que `[modules] order`):

  | Box | Contenido | Altura base |
  |---|---|---|
  | Red | ↓/↑, adaptador principal, IP y puerta de enlace, botón **Copiar IP** | 104 |
  | Rendimiento | CPU / RAM / GPU (o VRAM) con barras, según `telemetry.metrics` | 126 |
  | Audio | Altavoz (clic = mute), porcentaje, deslizador maestro y salida predeterminada | 108 |
  | Reloj y fecha | Hora, segundos si el formato los pide, semana ISO, día largo y fecha | 126 |
  | Multimedia | Título, artista, álbum, anterior / play-pausa / siguiente; se oculta sin sesión SMTC | 112 |
  | Perfiles | Hasta 3 perfiles como chips (aplicar al clic); se oculta si no hay `[[profiles]]` | 74 + 30·filas |
  | *Vacío* | Aviso “No hay boxs activas. Abre Ajustes para añadirlas.” | 60 |

- La altura del panel se ajusta al contenido con un máximo igual al área de trabajo primaria menos márgenes; si no cabe, la **rueda del ratón** desplaza el contenido y se dibuja una barra de scroll fina.
- **Ajustes integrados** (botón de sliders en la cabecera del panel, o clic derecho → *Configurar panel…*):
  - zonas: interruptor general “Abrir al pasar el ratón por las zonas”, selección de cada una de las 6 zonas, grosor (1–40 px);
  - animación: activada, duración (0–600 ms en el deslizador de la UI; el TOML admite hasta 2000), estilo y curva;
  - boxs: subir (↑), bajar (↓), eliminar (×) y añadir las que falten. La UI impide quedar sin boxs o sin zonas mientras las hot zones estén activas;
  - todo se aplica y guarda **al instante** en `config.ui.toml` (ver [Configuración](#configuración)); *Volver* regresa al panel principal.
- **Persistencia sin tocar el TOML principal**: los ajustes de UI se guardan en un sidecar `config.ui.toml` junto al archivo de configuración y se aplican encima al arrancar y en cada recarga en caliente.
- **Modo barra clásica** (`hotzones.enabled = false`): la app arranca con la barra siempre visible en la esquina inferior derecha y sus paneles de siempre (mezclador, red, calendario, rendimiento, multimedia); *Configurar panel…* abre el mismo drawer en Ajustes y al cerrarlo se vuelve a la barra.

### Barra principal (modo clásico; orden y visibilidad configurables)

> Se muestra cuando `[hotzones] enabled = false`. Sus módulos son los mismos que las boxs del panel desplegable.

<p align="center">
  <img src="docs/screenshots/classic-bar.png" alt="Barra clásica de traypop" width="640">
</p>

| Módulo | Clave TOML | Compacto | Clic |
|---|---|---|---|
| Red | `net` | Icono Wi-Fi/Ethernet (arcos según señal), ↓/↑ en KB/s o MB/s | Panel de red |
| Telemetría | `telemetry` | Columnas CPU / RAM / GPU / VRAM configurables | Panel de rendimiento |
| Audio | `audio` | Altavoz, %, barra; rueda ±2 %, clic medio mute, clic/arrastre en barra | Panel mezclador |
| Reloj | `clock` | Hora + fecha + chip de semana ISO opcional | Calendario mensual |
| Multimedia | `media` | Nota, título y artista; **se oculta solo si no hay sesión SMTC** | Panel de controles |
| Perfiles | `profiles` | Nombre del perfil activo y `n/total`; **se oculta si no hay `[[profiles]]`** | Aplica y cicla al siguiente perfil |

Los módulos se dibujan en el orden de `[modules] order`; quitar una clave oculta ese módulo. La barra conserva el borde inferior fijo y **los paneles crecen hacia arriba dentro de la misma ventana** (sin ventanas adicionales), con botón `×` para cerrar. Un punto ámbar discreto avisa de errores de configuración o de estado.

### Audio (WASAPI / Core Audio)

- Volumen maestro real de Windows, mute, rueda, clic medio y barra arrastrable.
- **Mezclador por aplicación** (estilo EarTrumpet): sesiones activas con nombre/icono de proceso, volumen individual (`ISimpleAudioVolume`) y mute por sesión.
- **Selector rápido de dispositivos** de salida y entrada; cambiar el predeterminado usa `IPolicyConfig::SetDefaultEndpoint` para los tres roles (consola, multimedia, comunicaciones).
- Todo corre en un hilo COM MTA propio; la UI sólo intercambia comandos e instantáneas por canales.

### Red (IP Helper + WLAN API)

- Adaptadores activos con nombre, descripción, tipo (Ethernet/Wi-Fi/Otro), IPv4 local, puerta de enlace, velocidad de enlace y tráfico ↓/↑ por adaptador y agregado.
- Señal Wi-Fi (calidad 0–100 vía `WlanQueryInterface`), reflejada en los arcos del icono.
- Panel con hasta tres adaptadores activos y botón **Copiar IP** (portapapeles Win32, sin dependencias extra).

### Reloj y calendario

- Formato `chrono` configurable (`%H:%M`, `%H:%M:%S`, `%d/%m/%Y`, `%V`…), chip de semana ISO opcional y repintado alineado al segundo/minuto.
- Calendario mensual en español (semana de lunes a domingo), navegación ‹ › y botón **Hoy**, con el día actual resaltado.

### Telemetría y procesos

- Indicador compacto configurable: `metrics = ["cpu", "ram", "gpu", "vram"]` (elige subconjunto y orden).
- CPU (`GetSystemTimes`), RAM (`GlobalMemoryStatusEx`), uso de GPU y VRAM dedicada vía contadores PDH en inglés (`\GPU Engine(*)\Utilization Percentage`, `\GPU Adapter Memory(*)\Dedicated Usage`).
- Panel con tarjetas de CPU/RAM/GPU/VRAM y **top 5 procesos** por CPU (desempate por RAM), con PID, % CPU, MB y botón para **finalizar el proceso** (`TerminateProcess`, protegidos PID 0/4/propio).
- La enumeración de procesos va a menor frecuencia (`process_poll_ms`) que las métricas.

### Perfiles rápidos de audio + pantalla

```toml
[[profiles]]
name = "Escritorio"
output_device = "G733"          # subcadena del nombre o id del endpoint
input_device = "Micrófono"
refresh_hz = 0                  # 0 = no tocar la pantalla
volume = 0.40

[[profiles]]
name = "TV"
output_device = "HDMI"
refresh_hz = 60
```

Un clic en el módulo `profiles` aplica el siguiente preset: cambia dispositivo de salida/entrada, volumen maestro y tasa de refresco de la pantalla primaria (`ChangeDisplaySettingsExW`, validado antes con `CDS_TEST`). Los errores se registran en el punto ámbar; los de audio aparecen además en el panel mezclador.

### Multimedia compacto (Windows Media Session / SMTC)

- Hilo propio con WinRT: `GlobalSystemMediaTransportControlsSessionManager`, `GetCurrentSession`, propiedades (título, artista, álbum), estado y controles.
- Módulo compacto con título/artista; panel con título, artista, álbum, app de origen y botones vectoriales **anterior / play-pausa / siguiente** (habilitados según `PlaybackControls`).
- Si no hay sesión relevante (Playing/Paused/Opened/Changing) el módulo y su panel desaparecen.

### Modo juego / pantalla completa

- `foreground::is_fullscreen_app_foreground()` detecta una ventana en primer plano de otro proceso que cubre el monitor, no está maximizada ni minimizada y no es el escritorio/shell.
- Al detectarla: oculta overlay y acrílico, descarta el drawer abierto, pone `paused = true` (los cinco workers —audio, red, telémetro, medios y hot zones— dejan de sondear y de pedir repintados) y sólo se comprueba el primer plano cada `fullscreen_check_ms`.
- Al salir de pantalla completa se refrescan los servicios. En modo clásico se restaura la barra; en modo hot zones la app sigue oculta hasta que el ratón vuelve a entrar en una zona (los eventos recibidos durante la pantalla completa se descartan).
- Se puede desactivar con `pause_on_fullscreen = false`.

### Tematización total por TOML

- Colores `#RRGGBB`/`#RRGGBBAA`, opacidad, radio, `padding_x`, `padding_y`, `module_gap`, tamaños de fuente y **tipografía** (`font_body`, `font_display`: presets `segoe`, `segoe-semibold`, `cascadia`, `cascadia-mono`, `consolas`, `consolas-bold`, `default`, o ruta a `.ttf`/`.otf`).
- Tema oscuro puro/OLED posible con `background = "#000000"` y `acrylic = false`.
- Todo (incluidas fuentes y perfiles) se recarga en caliente con debounce de 180 ms; una configuración inválida conserva la última válida.

### Ventana, bandeja y cierre seguro

- `WS_POPUP` + `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE`: fuera de Alt+Tab/barra de tareas, sin robar foco, encima del resto.
- Anclaje físico exacto (`SetWindowPos`) con escalado DPI; `work_area` respeta la barra de tareas incluso auto-oculta (`SHAppBarMessage(ABM_GETTASKBARPOS)`); `screen` usa el monitor completo.
- `hide_tray = true` oculta `TrayNotifyWnd` y lo restaura siempre: cierre normal (`on_exit`/`Drop`), menú *Salir*, `panic` (hook + `panic = "unwind"`), Ctrl+C/cierre de consola (`SetConsoleCtrlHandler`), y limpieza final en `main`.
- En modo hot zones el overlay nace oculto (`with_visible(false)`) y sólo se muestra mientras el panel está abierto; al cerrarse se oculta de nuevo sin destruir la ventana ni el event loop.
- Una subclase Win32 del overlay reenvía `WM_NCACTIVATE` con `lParam = -1` para que Windows no pinte una barra de título clásica sobre la app cuando el menú contextual nativo activa la ventana.
- Menú contextual nativo: *Recargar configuración*, *Configurar panel…* (abre el drawer en Ajustes), *Abrir config.toml* (Bloc de notas), *Salir*.

## Compilar y ejecutar desde el código

Requisitos: Windows 11, Rust estable ≥ 1.95 (`eframe 0.38.1`) y, para el instalador, [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup`).

```powershell
# Con la plantilla comentada
cargo run --release -- --config config.example.toml

# O con tu propia copia (la recarga en caliente vigila este archivo)
Copy-Item config.example.toml config.toml
cargo run --release -- --config config.toml

# Pruebas y lint
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Instalador + SHA-256 en dist\ (compila el release y llama a ISCC)
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

Sin `--config` se usa `%APPDATA%\traypop\config.toml` (se crea desde la plantilla en el primer arranque). `cargo run --release` no abre consola; para logs usa `cargo run` (debug).

> **Cómo se usa con la configuración por defecto:** la app arranca oculta (sin barra ni icono). Pasa el ratón por el **borde superior, izquierdo o derecho** de la pantalla y el panel se abrirá junto a esa zona; al retirar el ratón se cerrará solo. Desde el botón de sliders de la cabecera (o clic derecho → *Configurar panel…*) cambias zonas, animación y boxs. Si prefieres la barra clásica siempre visible, pon `enabled = false` en `[hotzones]` o desactívalo en Ajustes.

```text
USO:
    traypop [--config <ruta>]

OPCIONES:
    -c, --config <ruta>   Archivo TOML
    -h, --help            Ayuda
    -V, --version         Versión
```

## Interacción

| Zona / gesto | Acción |
|---|---|
| Pasar el ratón por una zona de borde (modo hot zones) | Abrir el panel desplegable junto a esa zona, con animación |
| Salir del panel y de las zonas (vista principal, abierto por zona) | Cerrar con animación tras `close_delay_ms` |
| Botón de sliders en la cabecera del panel | Abrir Ajustes (zonas, animación, boxs) |
| Clic en *Volver* / `×` del panel | Volver a la vista principal / cerrar el panel |
| Rueda dentro del panel | Desplazar las boxs si no caben |
| Clic en *Copiar IP* / altavoz / deslizador / controles multimedia / chip de perfil | Copiar IP, silenciar, fijar volumen, play-pausa, etc. |
| Rueda sobre audio | ± `scroll_step` (0.02 por defecto) |
| Clic medio sobre audio | Silenciar / reactivar maestro |
| Clic o arrastre en la barra de audio | Fijar volumen maestro absoluto |
| Clic en icono/porcentaje de audio | Abrir/cerrar mezclador y dispositivos |
| Clic en red / telemetría / multimedia | Abrir/cerrar su panel |
| Clic en reloj | Abrir/cerrar calendario |
| Clic en perfiles | Aplicar el siguiente perfil y ciclar |
| Clic en `×` del panel | Cerrar panel y recuperar altura de barra |
| Clic derecho en cualquier punto | Menú nativo (recargar, configurar panel, abrir config, salir) |
| Guardar `config.toml` | Recarga en caliente |

## Configuración

Referencia completa y comentada en [`config.example.toml`](config.example.toml). Resumen de secciones:

- `[window]`: `anchor` (`work_area`/`screen`), márgenes, `width` (640 por defecto), `height`, `acrylic`, `hide_tray`, `no_activate`.
- `[theme]`: colores, `acrylic_wash`, `panel_opacity`, `corner_radius`, `font_body`, `font_display`, tamaños (`clock_size`, `date_size`, `volume_size`, `label_size`), `padding_x`, `padding_y`, `module_gap`.
- `[modules]`: `order = ["net", "telemetry", "audio", "clock", "media", "profiles"]`.
- `[clock]`: `format`, `date_format`, `show_date`, `show_week`.
- `[volume]`: `scroll_step`, `poll_ms`.
- `[network]`: `poll_ms`.
- `[telemetry]`: `metrics`, `poll_ms`, `process_poll_ms`, `top_processes` (1–5).
- `[media]`: `poll_ms`.
- `[behavior]`: `pause_on_fullscreen`, `fullscreen_check_ms`.
- `[hotzones]`: `enabled` (por defecto `true`), `thickness` (1–40), `zones` (`top_left`, `top_right`, `left_top`, `left_bottom`, `right_top`, `right_bottom`), `open_delay_ms` (0–2000), `close_delay_ms` (0–5000).
- `[animation]`: `enabled`, `duration_ms` (0–2000), `style` (`slide`, `fade`, `slide_fade`), `easing` (`linear`, `ease_out_cubic`, `ease_in_out_cubic`, `ease_out_back`).
- `[drawer]`: `width` (300–640, por defecto 420), `margin` (0–80, por defecto 12).
- `[[profiles]]`: `name`, `output_device`, `input_device`, `refresh_hz`, `volume`.

**Ajustes guardados desde la UI (`config.ui.toml`).** Lo que cambias en la pantalla de Ajustes (hot zones, animación y orden de boxs) se escribe en un archivo aparte junto al TOML principal: `config.toml` → `config.ui.toml` (en general, la misma ruta con la extensión cambiada a `ui.toml`). El TOML principal nunca se reescribe desde la app, así que conserva tus comentarios; el sidecar se aplica **encima** al arrancar y al recargar. Consecuencia: mientras exista ese sidecar, sus secciones (`hotzones`, `animation`, `drawer`, `modules`) tienen prioridad sobre el TOML principal; si quieres volver a controlarlas sólo desde `config.toml`, borra `config.ui.toml`. Un sidecar inválido se ignora con aviso (punto ámbar y stderr) conservando la configuración del TOML principal.

Notas:

- Para reemplazo total de la bandeja: `anchor = "screen"`, `hide_tray = true` y ajusta `margin_y` a la altura de tu barra de tareas. En Windows 11 con barra auto-oculta, `work_area` es más seguro.
- Las hot zones usan el área de trabajo primaria efectiva (igual que `anchor = "work_area"`), por lo que no se activan sobre la franja de una barra de tareas auto-oculta.
- Los formatos `%a`/`%A`/`%b` de `chrono` salen en inglés (no se activó `unstable-locales`); los numéricos no.
- `acrylic = true` usa la silueta redondeada de DWM (≈ 8 px lógicos o recta si `corner_radius < 2`). Con `acrylic = false` el radio del TOML se respeta exacto.

## Estructura del proyecto

```text
traypop/
├── Cargo.toml / Cargo.lock
├── build.rs                    # recursos Windows del .exe (icono y propiedades de versión)
├── config.example.toml         # plantilla comentada (embebida con include_str!)
├── LICENSE                     # MIT
├── README.md
├── assets/                     # icon.png / icon.ico / icon-64.rgba (icono de la app)
├── installer/
│   ├── traypop.iss             # script de Inno Setup 6 (instalador por usuario)
│   └── LEEME.txt               # guía que muestra el instalador al terminar
├── scripts/
│   └── build-installer.ps1     # compila release + instalador + SHA-256 en dist\
├── .github/workflows/
│   ├── ci.yml                  # fmt, clippy y tests en windows-latest
│   └── release.yml             # build + Inno Setup + atestación + release al empujar un tag v*
├── docs/
│   ├── ARQUITECTURA.md
│   └── screenshots/            # capturas usadas en este README
└── src/
    ├── main.rs                 # CLI, DPI, icono, NativeOptions, arranque y apagado seguro
    ├── app.rs                  # eframe::App: barra clásica, drawer animado, hot zones, perfiles, game mode, hot reload
    ├── config.rs               # modelo serde, defaults, validación, carga y sidecar de ajustes de UI
    ├── config_watcher.rs       # notify sobre el directorio + debounce
    ├── state.rs                # contratos backend↔UI (Audio/Network/Telemetry/MediaSnapshot)
    ├── platform/               # backend Windows puro (sin egui)
    │   ├── audio.rs            # WASAPI maestro, sesiones, dispositivos, IPolicyConfig
    │   ├── network.rs          # IpHelper (GetIfTable2/GetAdaptersAddresses) + WLAN
    │   ├── telemetry.rs        # CPU/RAM/PDH GPU + procesos + TerminateProcess
    │   ├── media.rs            # SMTC WinRT en hilo propio
    │   ├── hotzones.rs         # sondeo de zonas sensibles (GetCursorPos) y geometría del croquis
    │   ├── display.rs          # tasa de refresco (ChangeDisplaySettingsExW)
    │   ├── foreground.rs       # detección de pantalla completa
    │   ├── clipboard.rs        # copiar texto (Win32)
    │   ├── process.rs          # nombre de proceso por PID
    │   ├── tray.rs             # TrayNotifyWnd + panic hook + Ctrl+C
    │   └── win32.rs            # estilos, DWM, anclaje/DPI, geometría del drawer, subclase WM_NCACTIVATE, menú, AcrylicBackdrop
    └── ui/                     # presentación (egui); sin Win32 ni COM
        ├── theme.rs            # tokens + carga de fuentes configurables
        ├── icons.rs            # iconos vectoriales (altavoz, wifi, ethernet, nota, etc.)
        ├── widgets.rs          # botones, slider, barras, truncado, formato de velocidad
        ├── drawer.rs           # panel desplegable: cabecera y boxs de información
        ├── settings.rs         # pantalla de Ajustes (zonas, animación, orden de boxs)
        ├── modules/            # módulos compactos de la barra clásica
        │   ├── clock.rs, volume.rs, network.rs, telemetry.rs, media.rs, profiles.rs
        └── panels/             # paneles desplegables de la barra clásica
            ├── mixer.rs, network.rs, calendar.rs, telemetry.rs, media.rs
```

Separación estricta: `ui/**` no importa `windows`; `platform/**` no pinta ni conoce egui. El detalle de flujos, contratos y decisiones está en [`docs/ARQUITECTURA.md`](docs/ARQUITECTURA.md).

## Dependencias (`Cargo.toml`)

| Crate | Versión | Features | Uso |
|---|---|---|---|
| `eframe` | 0.38.1 | `glow`, `default_fonts` (sin defaults) | Render OpenGL; sin `wgpu`, `accesskit`, `clipboard` ni backend web |
| `windows` | 0.101.0 | `std` + WinRT (`Foundation`, `Foundation_Collections`, `Media_Control`, `Media_MediaProperties`) + features Win32 acotadas | Core Audio, IpHelper, WLAN, PDH, procesos, DWM, display, portapapeles, SMTC |
| `chrono` | 0.4.46 | `clock`, `std` | Hora local y calendario |
| `serde` / `toml` | 1.0.230 / 1.2.3 | `derive`+`std` / `parse`+`serde` | Configuración |
| `notify` | 9.0.1 | sin defaults | Hot reload (`ReadDirectoryChangesW`) |
| `raw-window-handle` | 0.6.2 | — | Obtener `HWND` desde `CreationContext` |
| `winresource` (build) | 0.1 | — | Icono y propiedades de versión del `.exe` (`build.rs`, sólo Windows) |

Perfil release: `opt-level = "s"`, `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "unwind"` (necesario para restaurar la bandeja en `Drop`/panic).

## Rendimiento medido

Build `--release` con `traypop.exe` (icono y versión incrustados), Windows 11 Pro 26200, RTX 4070 Ti SUPER, 2560×1440, `config.example.toml` con todos los servicios activos (audio, red, telemetría+procesos, SMTC, hot zones y comprobación de pantalla completa):

| Métrica | Resultado |
|---|---|
| Binario (`traypop.exe`, release v0.1.1 compilada en CI) | **5,39 MB** (5 650 944 bytes); 5,46 MB (5 725 184 bytes) en la build local con Rust 1.100.1 |
| Instalador (`traypop-0.1.1-windows-x86_64-setup.exe`) | **3,83 MB** (4 010 570 bytes; compresión LZMA2/máx de Inno Setup) |
| Portable (`traypop-0.1.1-windows-x86_64-portable.zip`) | **2,42 MB** (2 536 781 bytes; ZIP con `traypop.exe`, README, LICENSE y plantilla) |
| Arranque en modo hot zones | ventana (oculta) creada a los **20–35 ms** de iniciar el proceso (3 arranques en caliente) |
| Arranque en modo clásico (`enabled = false`) | barra visible a los **126–155 ms** (3 arranques en caliente, medido desde la creación del proceso) |
| Primera apertura por zona (80 ms de retardo + 220 ms de animación) | ventana visible a los **198–230 ms** de entrar en la zona; animación completa en ~430 ms |
| CPU en reposo en modo hot zones (oculto) | **141–188 ms por 15 s** ≈ 0,9–1,3 % de un núcleo (worker de zonas a 25 ms + 4 workers) |
| CPU con el drawer abierto y el ratón dentro | **312 ms por 15 s** ≈ 2,1 % de un núcleo (respaldo de repintado a 5 fps + workers) |
| CPU en modo clásico (barra visible) | **94 ms por 15 s** ≈ 0,6 % de un núcleo |
| Memoria recién arrancado (hot zones, acrílico aún sin crear) | WS 79,1–81,4 MB · Private 69,9–73,9 MB |
| Memoria tras abrir/cerrar el drawer (acrílico creado) | WS 93,6–97,4 MB · Private 87,5–93,1 MB · WS privado 55,9–59,7 MB |
| Memoria en modo clásico | WS 85,3 MB · Private 77,8 MB · WS privado 47,9 MB |
| Hilos / handles | 20–21 / 438–443 |

### Sobre la meta de < 15 MB y < 100 ms

- **RAM:** no se cumple con `eframe` + OpenGL y cinco workers. Recién arrancado en modo hot zones ocupa 79–81 MB de WS (70–74 MB privados) y, tras crearse la ventana auxiliar de acrílico al abrir el drawer, sube a 94–97 MB de WS (88–93 MB privados; WS privado 56–60 MB). En modo clásico se queda en 85,3 MB de WS / 77,8 MB privados / 47,9 MB de WS privado. El grueso sigue siendo el contexto gráfico/driver, más WinRT/PDH y los hilos. Para bajar de 15 MB hay que sustituir egui por Win32 + Direct2D/DirectWrite o GDI; el backend y la configuración actuales se podrían conservar.
- **Arranque:** la ventana oculta del modo hot zones está lista en 20–35 ms; la barra visible del modo clásico tarda 126–155 ms en aparecer (incluye crear el contexto OpenGL y pintar el primer frame). El primer arranque en frío medido en la versión anterior fue de 190 ms por carga de DLLs/contexto.
- **CPU:** en modo hot zones oculto el hilo de UI duerme; el gasto extra frente al modo clásico (~0,4–0,7 % de un núcleo) es el sondeo de `GetCursorPos` cada 25 ms del worker de zonas. Con el drawer abierto se añade el respaldo de repintado a 5 fps (el autocierre ya no sondea a 25 fps: el evento de salida del ratón despierta a egui y se programa un único repintado para el vencimiento de `close_delay_ms`). En modo juego/pantalla completa todos los workers se pausan y la CPU cae prácticamente a 0. Para reducir más en reposo se puede subir `poll_ms`/`process_poll_ms`, desactivar hot zones o quitar módulos/servicios.
- Las cifras dependen de la máquina, GPU, sesión y número de procesos; mide en tu equipo.

## Transparencia y acrílico

- **`acrylic = false`** está verificado de extremo a extremo: el framebuffer OpenGL compone alfa por píxel, con esquinas redondeadas reales y el radio exacto del TOML. Es el modo recomendado para OLED puro (`background = "#000000"`).
- **`acrylic = true`** crea una ventana auxiliar nativa sin GPU con `DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW` justo detrás del overlay (DWM no compone bien el backdrop sobre el surface OpenGL; es el mismo motivo por el que GPUI/Zed usa la API oficial DWM en su renderer). La API se validó con una ventana de prueba nativa (blur real sobre franjas de colores). Durante la sesión de pruebas este equipo pasó a un estado de fallback de DWM (gris sólido) y no fue posible revalidar el blur sobre el helper; si eso ocurre, usa `acrylic = false`.
- El acrílico no inyecta DLLs en `explorer.exe` ni usa APIs indocumentadas.
- Con el drawer, los estilos con fundido (`fade` / `slide_fade`) ocultan el acrílico durante la animación (no puede fundirse con el overlay) y lo muestran al completar la apertura; `slide` puro lo mantiene alineado en cada frame. El overlay es transparente por píxel, así que el fundido se ve igual con `acrylic = true` o `false`.

## Limitaciones y notas honestas

- **Hot zones:** sólo se definen en el monitor primario y sobre su área de trabajo efectiva; no hay zona en el borde inferior. El sondeo es de 25 ms (latencia mínima ≈ 25 ms + `open_delay_ms`), así que un roce muy rápido contra el borde puede no abrir el panel. Las zonas no se dibujan en pantalla (son invisibles) y se eligen entre las seis del croquis.
- **Detección de pantalla completa en modo hot zones:** con el drawer cerrado el hilo de UI duerme hasta que llega un evento de zona, el watcher o el fin de una pausa; la comprobación de primer plano se hace al despertar, antes de abrir. Si una app pasa a pantalla completa con el drawer abierto, se oculta y se descarta el drawer en la siguiente comprobación (`fullscreen_check_ms`).
- **Autocierre:** sólo aplica al Dashboard abierto por una zona; Ajustes y las aperturas desde *Configurar panel…* no se cierran solos (hay que usar la X o *Volver*). Si al volver de Ajustes al Dashboard el ratón queda fuera del panel, el autocierre empieza a contar.
- **Sidecar `config.ui.toml`:** mientras exista, sus secciones `hotzones`, `animation`, `drawer` y `modules` tienen prioridad sobre `config.toml`; si editas esas secciones en el TOML principal no verás el cambio hasta borrar el sidecar. La app nunca reescribe `config.toml`.
- **Ajustes:** la UI permite duración de animación 0–600 ms (el TOML admite hasta 2000) y grosor de zona 1–40; no hay reordenación por arrastre (se usan ↑/↓) ni botón de restablecer valores. Los cambios se aplican y guardan al instante, sin botón Guardar.
- **Scroll del drawer:** está implementado (rueda + barra de scroll) para pantallas donde el contenido no cabe; en el equipo de pruebas (2560×1440 al 100 %) el contenido máximo cabe entero, así que no se ejercitó con contenido desbordado.
- **Temperatura GPU:** no se muestra; se muestran uso de GPU y VRAM dedicada vía PDH. Leer temperatura requiere NVML/ADL o similar (dependencia externa).
- **Wi-Fi:** la señal se consulta con WLAN API; el equipo de pruebas no tenía adaptador Wi-Fi, por lo que sólo se validó la ruta Ethernet/virtual. Los adaptadores virtuales activos (ZeroTier, VirtualBox, etc.) también aparecen en el panel de red.
- **Sesiones de audio:** el panel mezclador clásico no tiene scroll; si hay más sesiones/dispositivos de los que caben, se muestran los primeros (dispositivos ordenados con el predeterminado primero; sesiones por nombre).
- **Red:** el panel clásico muestra como máximo tres adaptadores activos.
- **Multimedia:** el nombre de la app de origen depende de lo que publique SMTC; se probó play/pausa y anterior/siguiente comparten la misma vía `TrySkip*Async`.
- **Perfiles:** al cambiar la tasa de refresco, Windows puede reposicionar el cursor momentáneamente. Los filtros de dispositivo coinciden por id exacto o subcadena del nombre (sin distinguir mayúsculas).
- **Monitor único:** el anclaje, las zonas y el drawer usan el monitor primario.
- **Sin instancia única:** dos instancias podrían pelearse por `TrayNotifyWnd`.
- **Calendario:** sin navegación por teclado ni selección de fechas; sólo mes anterior/siguiente/Hoy.
- **Idioma:** textos de UI en español; nombres de día/mes de `chrono` en inglés si se usan `%a/%A/%b`.

## Verificación realizada

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y **28 tests unitarios** en verde (incluye geometría de las seis zonas, escalado DPI, áreas degeneradas y round-trip/validación del sidecar de UI).
- Pruebas manuales en Windows 11 (release final y build debug):
  - **Hot zones + drawer (release):**
    - apertura por las zonas `top_left`, `top_right`, `right_bottom` y `left_bottom` anclando el panel en la esquina correcta (p. ej. `top_right` → 2128,12–2548,686; `right_bottom` → 2128,706–2548,1380) con la ventana visible a los 198–230 ms de entrar en la zona;
    - animación de deslizamiento verificada muestreando `GetWindowRect` cada ~30 ms: borde superior `y = −525 → −320 → −173 → −71 → −19 → 5 → 11 → 12`; borde derecho `x = 2537 → 2392 → 2283 → 2208 → 2163 → 2138 → 2133 → 2128`;
    - autocierre con `close_delay_ms = 300`: con el ratón dentro permanece abierto; al salir sigue visible a 124–232 ms, empieza a cerrarse a ~300 ms (`y = 3` / `x = 2134`) y queda oculto a los ~540–640 ms; con `close_delay_ms = 5000` (debug) seguía visible a 1,5 s y oculto a 6,1 s; al volver a entrar durante el cierre (400 ms fuera) se cancela y reabre;
    - la X cierra siempre; Ajustes no se autocierra (1,5 s con el ratón fuera y sigue abierto); *Volver* regresa al Dashboard y, al salir el ratón, se autocierra (oculto a 1,2 s);
    - boxs del dashboard con datos reales: Red (IP 192.168.4.2, puerta, *Copiar IP*), Rendimiento (CPU/RAM/GPU), Audio (100 %, G733, deslizador), Reloj (hora, semana 52, fecha larga) y Multimedia (título/artista/álbum de SMTC con controles);
  - **Ajustes y persistencia:**
    - cambiar estilo (`slide`), duración (266 ms), eliminar Red y subir Audio desde la UI escribe el sidecar y, tras reiniciar, el panel muestra Audio → Rendimiento → Reloj → Multimedia sin Red;
    - dejar una sola zona (`right_bottom`) desde la UI: se impide quitar la última mientras hot zones está activo; el sidecar guardado refleja `zones = ["right_bottom"]`;
    - activar hot zones desde Ajustes en modo clásico guarda `enabled = true` y, al cerrar con la X, el overlay se oculta;
  - **Menú contextual y modo clásico:**
    - *Configurar panel…* abre Ajustes (barra clásica → drawer 2128,12–2548,832 → *Volver* → Dashboard 2128,12–2548,686 → X → barra 1910,1320–2550,1384); desde el drawer abierto por zona también abre Ajustes;
    - la subclase `WM_NCACTIVATE` elimina la barra de título clásica que Windows pintaba sobre la app mientras el menú nativo estaba abierto (verificado con capturas antes/después en clásico y hot zones);
  - **Instalador y nombre `traypop` (release 0.1.0):**
    - instalación silenciosa del `traypop-0.1.0-windows-x86_64-setup.exe` (`/VERYSILENT`): código de salida 0; instala `traypop.exe` (ProductName `traypop`, versión 0.1.0.0), `config.example.toml`, `README.md`, `LICENSE`, `LEEME.txt`, `unins000.exe/.dat` en `%LOCALAPPDATA%\Programs\traypop`; crea `traypop.lnk` en el menú Inicio del usuario y la entrada `traypop 0.1.0` (Publisher `roninwuajkja`, DisplayIcon y UninstallString correctos) en `HKCU\...\Uninstall`; sin UAC;
    - el `traypop.exe` instalado sin argumentos crea `%APPDATA%\traypop\config.toml`, arranca oculto y abre el panel al pasar el ratón por `top_left` (título «traypop» en la cabecera); capturas nuevas en `docs/screenshots/`;
    - desinstalación silenciosa (`unins000.exe /VERYSILENT`): elimina la carpeta de instalación, el acceso directo, la clave de desinstalación y `%APPDATA%\traypop`;
  - **Publicación (GitHub):**
    - repositorio público [roninwuajkja/traypop](https://github.com/roninwuajkja/traypop) con CI (`ci.yml`: fmt, clippy y 28 tests en `windows-latest`) y `release.yml` (tests, `cargo build --release --locked`, Inno Setup, ZIP portable, atestación con `actions/attest-build-provenance@v4` y `gh release create`);
    - releases [v0.1.0](https://github.com/roninwuajkja/traypop/releases/tag/v0.1.0) y [v0.1.1](https://github.com/roninwuajkja/traypop/releases/tag/v0.1.1) (vigente, marcada *Latest*): la v0.1.1 publica `traypop-0.1.1-windows-x86_64-setup.exe` (4 010 570 bytes; SHA-256 `de524d52…b0b8e7`), `traypop-0.1.1-windows-x86_64-portable.zip` (2 536 781 bytes; SHA-256 `e706ddb8…3640ba`) y los `.sha256` de ambos; hashes comprobados tras descargar y `gh attestation verify` correcto en los dos archivos;
    - `traypop.exe --version` imprime `traypop 0.1.1` y `--help` lista el uso (ambos con código 0, sin crear configuración ni ventana);
    - ZIP portable descargado y descomprimido: `traypop.exe --version` → `traypop 0.1.1`; instalación silenciosa del instalador descargado de la release y **actualización in-place 0.1.0 → 0.1.1** correcta (versión de archivo y de *Aplicaciones instaladas* = 0.1.1), acceso directo en el menú Inicio, arranque oculto, apertura por zona `top_left`, creación de `%APPDATA%\traypop\config.toml` y cierre con X;
  - **Rustyard ([PR #662](https://github.com/rustyardorg/rustyard/pull/662)):**
    - comprobación automática de la v0.1.0: Provenance ✅, Source commit ✅, Dependencies ✅, Red flags ✅, Publisher ➖ (cuenta con menos de 90 días), Build match ➖, VirusTotal ❌ (APEX, Cylance y DeepInstinct marcaban el `.exe` de Inno Setup: 3 de 63 motores; el límite es 2);
    - la v0.1.1 añade el ZIP portable y el manifiesto instala desde él (`type = "zip"`, `asset_pattern = "traypop-*-windows-x86_64-portable.zip"`). Nueva comprobación (commit `ce22919` del fork): **VirusTotal ✅ 0 de 64 motores**, Provenance ✅, Source commit ✅, Dependencies ✅, Red flags ✅ (41 archivos), Build match ✅ (40 crates del ZIP en `Cargo.lock`), Publisher ➖, Sandbox ➖ (no hay binario Linux); queda 👀 **Source review** (la ejecuta un mantenedor) y el merge. Etiqueta actual del PR: `waiting on maintainer`, sin fallos; cuando se mergee aparecerá en `https://rustyard.store/apps/traypop/`;
  - **Pruebas previas conservadas:** barra completa con red, telemetría, audio, reloj y multimedia SMTC; rueda/mute/arrastre y cambio de volumen externo reflejado por el worker; mezclador con dispositivos de salida/entrada y sesiones reales (`brave.exe`, `Mystify.exe`, etc.); panel de red con IP/puerta de enlace y **Copiar IP** verificado en el portapapeles; panel de rendimiento con CPU/RAM/GPU/VRAM y top 5 procesos; finalización de un proceso de prueba; calendario con navegación a enero 2027 y vuelta con *Hoy*; pausa/reanudación real vía SMTC; perfiles de volumen (55 % / 30 %), salida (G733 ↔ Realtek Digital Output) y refresco (360 Hz ↔ 120 Hz); modo pantalla completa; recarga en caliente, configuración inválida, `hide_tray` + salida limpia, Ctrl+C y pruebas previas de menú contextual.

## Trabajo futuro

- Multimonitor (`monitor = N`) para anclaje, hot zones y drawer; instancia única con mutex con nombre.
- Zonas personalizables (posición/longitud) y editor visual; reordenar boxs arrastrando y botón *Restablecer ajustes* / borrar sidecar desde la UI.
- Reducir el coste del sondeo de zonas (pausa adaptativa sin actividad de ratón) y validar el drawer en pantallas pequeñas o con DPI alto (scroll con contenido desbordado).
- Temperatura GPU opcional (NVML/ADL) y selector de métricas de proceso (CPU/RAM/IO).
- Scroll en el panel mezclador y de red clásicos para listas largas.
- Selector de modo de pantalla completo (resolución + tasa) en perfiles.
- Atajos de teclado globales opcionales para perfiles y para abrir Ajustes.
- Sustituir la capa de render por Win32 + Direct2D si se quiere cumplir < 15 MB de RAM.

## Licencia

[MIT](LICENSE) © 2026 roninwuajkja. El código fuente está en [github.com/roninwuajkja/traypop](https://github.com/roninwuajkja/traypop).
