# Arquitectura de traypop

Documento vivo de decisiones, límites entre capas y flujos internos.

## 1. Principios

1. **La UI no toca Windows.** `src/ui/**` sólo usa `egui`, `crate::config`, `crate::state` y `crate::ui`. No importa `windows`, no crea hilos y no llama a `send_viewport_cmd`.
2. **El backend no pinta.** `src/platform/**` sólo usa `windows`, `std` y tipos de `config`/`state`. La única dependencia de eframe es obtener el `HWND` y el `egui::Context` que los workers usan para despertar el event loop (`request_repaint`).
3. **Nada bloquea el hilo de UI.** Audio (COM MTA), red, telemetría y multimedia (WinRT) viven en hilos propios; la UI envía comandos y consume instantáneas por canales `mpsc`.
4. **Repintado bajo demanda.** Sin bucle permanente: se repinta por entrada, por snapshot nuevo, al cambiar segundo/minuto, por debounce del watcher, por el anclaje cada 2 s, por la comprobación de pantalla completa o (sólo con `Only traypop`) por el watchdog de 1 s que mantiene oculta la barra de tareas. La única animación (apertura/cierre del drawer) pide repintado continuo mientras dura y el vsync marca el ritmo; con el drawer cerrado en modo hot zones el hilo de UI duerme y sólo lo despierta un evento de zona, el watcher o el fin de una pausa.
5. **Pausa real en modo juego.** Un `Arc<AtomicBool>` compartido (`paused`) detiene los sondeos y los repintados de los workers cuando hay una app a pantalla completa en primer plano; el hilo de UI sólo comprueba el primer plano cada `fullscreen_check_ms`.
6. **Recursos restaurados siempre.** La barra de tareas oculta y las ventanas auxiliares se liberan por `Drop`, `on_exit`, hook de panic, manejador de consola y limpieza final en `main`; una marca en la propia barra permite restaurarla al arrancar tras un kill forzado.
7. **Configuración inválida nunca es fatal.** Se valida antes de aplicar; si falla, se conserva la última configuración buena y se marca un punto ámbar.
8. **La UI no pisa el TOML principal.** Los ajustes editables desde la app se guardan en un sidecar (`config.ui.toml`) que se aplica encima del principal; si el sidecar es inválido se descarta completo (validación sobre copia) y se sigue con el principal.

## 2. Capas y regla de dependencias

```text
                    ┌──────────────────────────────┐
                    │            main.rs           │
                    │ CLI · DPI · NativeOptions    │
                    └──────────────┬───────────────┘
                                   │ crea
                    ┌──────────────▼───────────────┐
                    │            app.rs            │
                    │ eframe::App · layout · ciclo │
                    └───┬───────────┬──────────┬───┘
                        │           │          │
             ┌──────────▼──┐  ┌─────▼─────┐  ┌─▼──────────────┐
             │   ui/**     │  │ config.rs │  │  platform/**   │
             │ egui puro   │  │ watcher   │  │ Win32 / COM    │
             └──────┬──────┘  └───────────┘  │ WinRT / PDH    │
                    │                        └───────┬────────┘
                    └──────────► state.rs ◄─────────┘
                         (contratos de datos)
```

- `state.rs` contiene los contratos backend→UI: `AudioSnapshot` (maestro, dispositivos y sesiones), `NetworkSnapshot`, `TelemetrySnapshot` y `MediaSnapshot`.
- `config.rs` es dominio compartido: lo leen `app`, `ui/theme`, `ui/drawer`, `ui/settings` y `platform/win32`/`platform/hotzones` (rectángulo físico y geometría de zonas).
- `app.rs` traduce acciones de UI (`VolumeActions`, `MixerActions`, `drawer::DashboardActions`, `settings::SettingsActions`, etc.) en comandos de backend, decide qué panel/drawer está abierto y persiste los ajustes de UI en el sidecar.

## 3. Árbol actual

```text
raíz/
├── build.rs              # winresource: icono (assets/icon.ico) y propiedades de versión del .exe
├── assets/               # icon.png (256), icon.ico (multirresolución), icon-64.rgba (icono de ventana egui)
├── installer/            # traypop.iss (Inno Setup 6), wizard-large.bmp/wizard-small.bmp, LEEME.txt, RELEASE_NOTES.md
├── scripts/              # build-installer.ps1 (cargo release, ISCC, ZIP portable y SHA-256 en dist/)
└── .github/workflows/    # ci.yml (fmt/clippy/tests), release.yml (build + instalador + atestación + release)
src/
├── main.rs               # + icono de ventana embebido (include_bytes! de assets/icon-64.rgba)
├── app.rs
├── config.rs
├── config_watcher.rs
├── i18n.rs               # Lang (Es/En) y tr(); sin dependencias ni tablas externas
├── state.rs
├── platform/
│   ├── mod.rs
│   ├── audio.rs          # maestro + sesiones + dispositivos + IPolicyConfig
│   ├── network.rs        # IpHelper + WLAN + tráfico
│   ├── telemetry.rs      # CPU/RAM/PDH GPU + procesos + kill
│   ├── media.rs          # SMTC (WinRT) en hilo propio
│   ├── hotzones.rs       # sondeo GetCursorPos (25 ms), geometría del croquis y detección fuera→dentro
│   ├── locale.rs         # idioma de pantalla de Windows (GetUserDefaultUILanguage), cacheado
│   ├── autostart.rs      # iniciar con Windows: HKCU\...\Run\traypop (leer/escribir/borrar)
│   ├── display.rs        # ChangeDisplaySettingsExW
│   ├── foreground.rs     # detección de pantalla completa
│   ├── clipboard.rs      # portapapeles Win32
│   ├── process.rs        # nombre de proceso por PID
│   ├── tray.rs           # ocultar/restaurar la barra de tareas (Shell_TrayWnd) + marca + watchdog + panic hook + Ctrl+C
│   └── win32.rs          # estilos, DWM, subclase WM_NCACTIVATE, anclaje/DPI, geometría del drawer, menú, AcrylicBackdrop
└── ui/
    ├── theme.rs          # tokens + fuentes configurables
    ├── icons.rs          # iconos vectoriales
    ├── widgets.rs        # botones, slider, barras, truncado, formato
    ├── drawer.rs         # cabecera del drawer, doble clic, boxs de información y scroll
    ├── card_details.rs   # fichas por caja (Red, Rendimiento, Audio, Reloj, Multimedia, Perfiles)
    ├── settings.rs       # pantalla de ajustes (aplicación, barra de tareas, zonas, animación, boxs, restablecer orden)
    ├── modules/
    │   ├── clock.rs, volume.rs, network.rs, telemetry.rs, media.rs, profiles.rs
    └── panels/
        ├── mod.rs        # shell común de panel (cabecera, cerrar, separador)
        ├── mixer.rs, network.rs, calendar.rs, telemetry.rs, media.rs
```

Los módulos futuros (p. ej. selector de modo de pantalla completo, más métricas de proceso, scroll en listas) se añaden como archivos nuevos sin romper esta separación.

## 4. Ventana única: barra clásica con paneles que crecen hacia arriba

> Aplica cuando `hotzones.enabled = false` (modo barra clásica). El modo por defecto (zonas sensibles + panel desplegable) se describe en la sección 5.

- La ventana se ancla por su borde inferior. `place_window(hwnd, cfg, extra_height)` calcula `altura_total = cfg.height + extra_height` y mantiene fijo `y + height`; el ancho no cambia.
- `app.rs` guarda `panel: Option<PanelKind>`; cada panel tiene una altura lógica fija (`Mixer 430`, `Network 380`, `Calendar 360`, `Telemetry 430`, `Media 230`). Al abrir/cerrar/cambiar panel se llama a `reposition_window`, que recoloca overlay y acrílico.
- Mientras el SO aplica el nuevo tamaño, `draw` detecta que `full.height()` aún no alcanza la altura objetivo y dibuja sólo la barra; cuando coincide, dibuja el fondo redondeado completo, el panel en la zona superior y la barra en la franja inferior de 64 px. En el cierre ocurre lo simétrico.
- El panel y la barra comparten una única tarjeta redondeada (separadas por una línea de 1 px), de modo que `AcrylicBackdrop` sigue siendo una sola ventana auxiliar alineada con el overlay.
- Los paneles no crean ventanas nuevas; todo ocurre dentro del mismo `HWND` y del mismo `egui::Context`.
- El clic derecho sigue abriendo el menú nativo en cualquier punto de la ventana.

## 5. Hot zones, drawer animado y ajustes

### 5.1 Zonas sensibles (`platform/hotzones.rs`)

- `HotZone`: `TopLeft`, `TopRight`, `LeftTop`, `LeftBottom`, `RightTop`, `RightBottom` (claves TOML `top_left`, …). `HotZone::ALL` conserva el orden del croquis.
- `hotzone_rects(zones, thickness_points)` consulta el área de trabajo primaria efectiva (`win32::primary_work_area`, el mismo recorte que `anchor = "work_area"`) y el DPI del sistema, y delega en la función pura `hotzone_rects_for(work, scale, zones, thickness)` (probada con geometría fija):
  - grosor `round(thickness · scale)` px (mínimo 1); margen lateral/de esquina `10 · scale` px; hueco central `14 · scale` px;
  - `TopLeft`/`TopRight`: franja superior de `work.left + inset` a `mid_x − gap/2` y de `mid_x + gap/2` a `work.right − inset`;
  - `LeftTop`/`LeftBottom` y `RightTop`/`RightBottom`: franjas laterales de `inset` a `mid_y − gap/2` y de `mid_y + gap/2` a `work.bottom − inset`. El borde inferior nunca tiene zona;
  - los rectángulos degenerados (área demasiado pequeña) se descartan.
- `HotZoneService::spawn(ctx, enabled, zones, thickness, paused)` crea el hilo `traypop-hotzones`. El worker usa `recv_timeout(25 ms)` sobre el canal de comandos (`Configure`, `Shutdown`), recalcula los rectángulos cada 1 s (por si cambian resolución, DPI o barra de tareas) y lee `GetCursorPos`. Sólo emite evento en la transición fuera→dentro de una zona y llama a `ctx.request_repaint()`; `latest_event()` drena el canal y devuelve el último.
- Con `paused` activo el worker traga eventos y actualiza `was_inside` (al salir de la pausa hace falta una nueva entrada). Con `enabled = false` no sondea el cursor.
- No hay hooks de ratón ni ventanas: las zonas no interceptan clics ni cambian el cursor.
- `app.rs` mantiene `pending_open: Option<(HotZone, Instant)>` para aplicar `open_delay_ms`; al vencer comprueba de nuevo `cursor_in_hotzones(...)` antes de abrir.

### 5.2 Sesión del drawer (`app.rs`)

- `DrawerSession { zone, source, screen, progress, closing, explicit_close, left_since, scroll, content_height, max_scroll, opacity, veil, reset_order_pending, applied, last_frame }`:
  - `source`: `HotZone` (abierto por una zona) o `Command` (abierto desde *Configurar panel…*);
  - `screen`: `Dashboard`, `Settings` o `Card(ModuleKind)` (ficha ampliada de una caja, abierta con doble clic);
  - `progress` ∈ [0, 1] avanza con `dt / duración` (dt acotado a 0,25 s; o salta a 0/1 si la animación está desactivada);
  - `veil` ∈ [0, 1] controla el fundido del relleno sólido sobre el acrílico en estilos con fade (ver más abajo);
  - `reset_order_pending`: en Ajustes, se pidió *Restablecer orden* y falta confirmar o cancelar;
  - `applied`: último `Placement` enviado a Win32; si el rectángulo no cambia (p. ej. frames de solo fundido) no se vuelve a llamar a `SetWindowPos`.
- Sólo puede existir un drawer. Abrirlo limpia `panel` (si venía del mezclador, desactiva sus detalles), refresca los servicios de red/telemetría/audio/medios y lo dibuja en el mismo `HWND`/`eframe`.
- **Geometría**: `win32::drawer_geometry(hwnd, corner, width, height, margin)` ancla un rectángulo físico a la esquina (`TopLeft`/`TopRight`/`BottomLeft`/`BottomRight`) del área de trabajo primaria con el DPI de la ventana. `drawer_corner(zone)` asigna `TopLeft|LeftTop → TopLeft`, `TopRight|RightTop → TopRight`, `LeftBottom → BottomLeft`, `RightBottom → BottomRight`. La altura deseada es `56 + content_height + 10`: en Dashboard la suma de cajas, en `Card(kind)` `card_height(kind)` (Red 364, Rendimiento 524, Audio 580, Reloj 456, Multimedia 252, Perfiles 200 vacía / 92 + filas·44) y en Settings la que devuelve `settings::show` (~886 lógicos con las secciones actuales), acotada por `max_drawer_height_points` (área de trabajo menos márgenes). Si el contenido no cabe, `max_scroll` habilita la rueda y la barra de scroll.
- **Animación**: `ease_value(t, easing)` implementa las cuatro curvas. Con `Slide`/`SlideFade` el placement se desplaza `remaining · distancia` en la dirección del borde de origen (`Top`: hacia arriba; `Left`: hacia la izquierda; `Right`: hacia la derecha) y `win32::apply_placement(..., show = true)` aplica el rectángulo físico en cada frame. Con `Fade`/`SlideFade` se aplica `ui.multiply_opacity(eased)` a todo el contenido. **Relevo suave al acrílico:** a partir de `progress ≥ 0.6` con estilos de fundido se muestra y sincroniza el `AcrylicBackdrop`, y `veil = 1 − smoothstep((progress − 0.6) / 0.4)` va bajando el relleno sólido oscuro que se pinta encima del acrílico (`panel_fill(true)` + `panel_fill(false)` escalado por `veil`), de modo que el fondo pasa del sólido al acrílico sin salto; `slide` puro mantiene el acrílico alineado en todos los frames y no usa `veil`. Al llegar a `progress = 0` en el cierre se oculta overlay/acrílico (modo hot zones) o se recoloca la barra clásica (modo clásico).
- Mientras la animación está en curso se pide repintado **continuo** (`ctx.request_repaint()`, sin temporizador de 16 ms): el vsync de OpenGL marca el ritmo y el frame dura lo que el monitor (60/144/360 Hz). Con el drawer abierto y estable no hay sondeo a 25 fps: al salir el ratón, el evento de salida del puntero despierta a egui, `update_drawer` fija `left_since` y programa un único repintado para el vencimiento de `close_delay_ms`; como respaldo (pérdida del evento, avance del reloj, snapshots) queda un repintado cada 200 ms, que es también el intervalo en Ajustes, en aperturas por comando o con el pin activo.
- **Autocierre**: sólo si `source == HotZone`, `screen == Dashboard`, `hotzones.enabled`, `!drawer.pinned` y no está `game_hidden`. Con `progress ≥ 0.999` se consulta `pointer_position()` y `cursor_in_hotzones(...)`; si el ratón está fuera del placement real y de todas las zonas se inicia `left_since` y, al superar `close_delay_ms`, `closing = true`. Si el ratón vuelve durante el cierre automático (`!explicit_close`), se cancela. La X marca `explicit_close` y cierra siempre; en `Settings` el autocierre no aplica. *Volver* cambia a `Dashboard` conservando `source`, así que si el drawer se abrió por zona vuelve a aplicar el autocierre.
- **Pin**: botón `drawer-pin` en la cabecera del Dashboard (`HeaderActions { close, settings, pin, back, content }`). Al pulsarlo se alterna `config.drawer.pinned` (estado global, no por zona), se guarda el sidecar y se limpia `left_since`. Con `pinned = true` el autocierre queda desactivado; la X sigue cerrando. El icono `icons::pin` se dibuja relleno en acento cuando está activo y en contorno si no.
- **Dibujo** (`ui/drawer.rs`): `shell()` pinta título/subtítulo, botones (pin y ajustes `sliders` en Dashboard, *Volver* en Settings y en `Card`, `X` siempre) y separador. El subtítulo recuerda *«doble clic en una caja: opciones»*. `show_dashboard()` recorre `dashboard_modules(cfg, media_available, media_playing)` (orden de `modules.order`; Multimedia se filtra si no hay sesión SMTC o si está en pausa y `media.show_when_paused = false`; Perfiles **siempre** aparece en el orden y, sin `[[profiles]]`, muestra una pista con ejemplo), dibuja cada box dentro de un `Ui` hijo con `set_clip_rect(content_rect)` (el recorte se aplica al painter y a los widgets) y devuelve `DashboardActions` (copiar IP, volumen/mute, controles SMTC, aplicar perfil, `open_card: Option<ModuleKind>`). Cada caja registra un `interact` con `Id::unique(("drawer-card", module.key()))` antes de sus botones/sliders para detectar **doble clic** sin quitar prioridad a los controles internos. La rueda se lee de los eventos crudos (`drawer_wheel_notches`) para desplazar `scroll` 36 px por muesca. Todas las cadenas visibles pasan por `i18n::tr(lang, es, en)` y las etiquetas de dominio (`HotZone::label(lang)`, `ModuleKind::label(lang)`, `AnimationStyle`, `Easing`, `TrayMode`) reciben `Lang`.
- **Fichas de caja** (`ui/card_details.rs`): al abrir `DrawerScreen::Card(kind)` se dibuja la ficha correspondiente con `show(...) -> CardActions` y `content_height`; `card_height(kind)` y `subtitle(kind)` centralizan altura y subtítulo. Fichas: **Red** (velocidades grandes, adaptador primario + Copiar IP, otros adaptadores, interruptor `cards.network_details`), **Rendimiento** (chips de `telemetry.metrics` con al menos una métrica, tarjetas 2×2 y top 5 procesos con finalizar), **Audio** (volumen maestro, chips de dispositivos de salida/entrada, mezclador por app; `SetDetailsActive(true)` y refresco sólo mientras la ficha está abierta, se desactiva al salir con `deactivate_card_details`), **Reloj** (4 formatos predefinidos, `show_date`, `show_week` y calendario reutilizando `panels::calendar::draw_body`), **Multimedia** (controles grandes y `media.show_when_paused`) y **Perfiles** (hasta 6 perfiles con Aplicar/Activo o guía con ejemplo `[[profiles]]`). `app.rs::apply_card_actions` aplica y guarda cada cambio en el sidecar.
- **Ajustes** (`ui/settings.rs`): `show(ui, content_rect, theme, lang, cfg, scroll, autostart, reset_pending)` dibuja la sección **Aplicación** (interruptor *Iniciar con Windows* y chips de idioma `UiLanguage::ALL`), **Barra de tareas de Windows** (chips `TrayMode::ALL`: *traypop + barra de tareas* / *Solo traypop*, con nota explicativa), zonas, animación y lista de boxs, y devuelve `SettingsActions` (`set_language`, `set_tray_mode`, `toggle_autostart`, `reset_order`, `confirm_reset`, `cancel_reset`, `toggle_hotzones`, `toggle_zone`, `set_thickness`, `toggle_animation`, `set_duration_ms`, `set_style`, `set_easing`, `move_up/down`, `remove_index`, `add_module`, `content_height`); no modifica nada por sí mismo. *Restablecer orden* activa `reset_pending`, que muestra un banner *¿Aplicar el orden por defecto?* con **Confirmar** (aplica `ModuleKind::ALL` y guarda) y **Cancelar**, y una vista previa de solo lectura del orden por defecto. `app.rs::apply_settings_actions` valida las reglas (no dejar `zones` vacío si las hot zones están activas, no dejar `order` vacío), muta `self.config`, recalcula `self.lang`/bandeja, reconfigura `HotZoneService` si cambiaron zonas/grosor/interruptor, escribe o borra el valor de autoarranque y guarda el sidecar con `config::save_ui_overrides`. Aplicación y guardado son inmediatos en el mismo frame.

### 5.3 Sidecar de ajustes de UI (`config.rs`)

- `ui_overrides_path(config_path)` = `config_path.with_extension("ui.toml")` (`config.toml` → `config.ui.toml`).
- `UiOverrides` admite `ui`, `tray`, `window` (sólo `hide_tray`, mediante `WindowOverride` parcial para no pisar anclaje/tamaño/márgenes), `cards`, `clock`, `hotzones`, `animation`, `drawer`, `media`, `telemetry` y `modules`; `apply_ui_overrides` clona la configuración base, sustituye las secciones presentes, valida el conjunto y sólo entonces confirma (`*config = merged`). Un sidecar corrupto o inválido deja intacta la base y devuelve error (la app lo muestra como aviso).
- `save_ui_overrides` escribe un TOML legible con todas las secciones editables (`[hotzones]`, `[animation]`, `[drawer]` con `width`/`margin`/`pinned`, `[ui]` con `language`, `[tray]` con `mode`, `[window]` con `hide_tray`, `[cards]`, `[clock]`, `[media]`, `[telemetry]`, `[modules]`); `load_or_create` y `load_existing` aplican el sidecar después de leer el principal, por lo que la recarga en caliente también lo respeta.
- El TOML principal nunca se reescribe desde la app; mientras exista el sidecar, esas secciones tienen prioridad. El instalador escribe un sidecar mínimo (sólo `[hotzones]` y/o `[tray]`) cuando la selección de su página difiere de los valores por defecto y no existe ya un sidecar; si existe, se salta la página (`ShouldSkipPage`) y no lo toca.

### 5.4 Modo clásico, menú y modo juego

- `[hotzones] enabled = false`: la ventana nace visible, `logic()` no sondea zonas y `ui()` ejecuta el dibujo clásico (sección 4). *Configurar panel…* abre el drawer con `source = Command` y `screen = Settings`; al cerrarlo, `finish_close_drawer` recoloca la barra clásica. Si se activan las hot zones desde Ajustes con el drawer abierto, el drawer sigue abierto hasta que se cierre; a partir de ahí la app vuelve a ocultarse.
- `MenuAction::Configure` (id 4) se añadió al menú nativo (`show_context_menu`); *Configurar panel…* abre Ajustes aunque ya hubiera un drawer en Dashboard.
- `set_game_hidden(true)` descarta el drawer, oculta overlay/acrílico y pausa los workers (incluido hot zones); `set_game_hidden(false)` deja la app oculta en modo hot zones (o reancla la barra en modo clásico) y refresca los servicios. En modo hot zones, mientras el drawer está abierto `logic()` descarta eventos de zona acumulados para no reabrir/cerrar de forma inesperada.
- Subclase del overlay: `install_overlay_subclass` (una vez tras crear el `HWND`) intercepta `WM_NCACTIVATE` y lo reenvía a winit/`DefWindowProc` con `lParam = -1`, de modo que el menú contextual nativo ya no pinta la barra de título clásica sobre la app (el evento de foco sigue llegando a winit).

### 5.5 Idioma, pin e inicio con Windows

- **Idioma (`i18n.rs`, `platform/locale.rs`, `config.rs`):** `Lang::{Es, En}` y `i18n::tr(lang, es, en)` (const fn, sin tablas ni dependencias). `UiLanguage::{Auto, Es, En}` vive en `[ui] language`; `UiLanguage::resolve(system_lang)` resuelve `Auto`. `locale::cached_system_language()` llama una vez a `GetUserDefaultUILanguage` (feature `Win32_Globalization`): si el idioma primario (`lang_id & 0x3FF`) es `0x0A` (español) → `Es`; cualquier otro → `En`. `TraypopApp` guarda `system_lang` y `lang`; `lang` se recalcula en `new`, `apply_config` (recarga en caliente) y al cambiar el idioma en Ajustes. El menú contextual nativo (`win32::show_context_menu(hwnd, lang)`) construye sus textos en UTF-16 con `tr` y los pasa a `AppendMenuW`. El instalador Inno Setup incluye inglés y español (`ShowLanguageDialog=auto`) y `LEEME.txt` es bilingüe.
- **Pin:** `DrawerConfig::pinned` (por defecto `false`) en `[drawer]`; el botón del drawer lo alterna y guarda el sidecar; `update_drawer` lo consulta para desactivar el autocierre.
- **Inicio con Windows (`platform/autostart.rs`, feature `Win32_System_Registry`):** valor `REG_SZ` llamado `traypop` en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, con el ejecutable actual entre comillas (funciona igual instalado o portable). `is_enabled()` sólo devuelve `true` si el valor existe y coincide (sin distinguir mayúsculas) con la ruta del ejecutable en curso; `set_enabled(true)` lo escribe y `set_enabled(false)` lo borra (ignora `ERROR_FILE_NOT_FOUND`). La app lee el estado en `new`/`apply_config`, lo alterna desde `apply_settings_actions` (`toggle_autostart`) y refresca `self.autostart`. El instalador ya no crea acceso directo en Inicio→Inicio automático; su desinstalador borra el valor con `reg delete` (`[UninstallRun]`).
- **Barra de tareas de Windows (`[tray] mode`, `platform/tray.rs`):** `TrayMode::{Both, TraypopOnly}` con valores TOML `both` / `traypop_only`; por defecto `Both`. El modo efectivo oculta la barra de tareas si `tray.mode == TraypopOnly || window.hide_tray` (`sync_system_tray`). En Ajustes la sección *Barra de tareas de Windows* muestra *traypop + barra de tareas* / *Solo traypop*; elegir *Both* también pone `window.hide_tray = false` y se persiste en el sidecar (`[tray] mode` y `[window] hide_tray`). La página del instalador añade la casilla *Solo traypop* (`[tray] mode = "traypop_only"`). Implementación: en Windows 11 la bandeja (red, volumen, reloj/fecha, iconos, chevron) es contenido XAML de `Shell_TrayWnd`; ocultar sólo `TrayNotifyWnd` no la quita y recortar la región de la barra deja la barra cortada a la mitad con widgets de terceros y el escritorio al descubierto. Por eso «Solo traypop» oculta la **barra de tareas completa** (`Shell_TrayWnd` y todas las `Shell_SecondaryTrayWnd`) con `ShowWindow(SW_HIDE)` y marca cada ventana con la propiedad `traypop.taskbar_hidden` (`SetPropW`); no queda ningún resto de barra ni bandeja. `TrayController::ensure()` (llamado por `maintain_system_tray` cada 1 s mientras el modo está activo) vuelve a ocultar cualquier barra visible (si Explorer la re-muestra o recrea). `clear_stale_hide()` al arrancar muestra las barras ocultas que conserven la marca (kill forzado); `restore_tray()` borra la marca y llama a `ShowWindow(SW_SHOW)` y se usa en `shutdown`, *Salir*, panic hook, manejador de consola y al final de `run_native`.
- **Animación fluida:** ver 5.2 (repintado continuo por vsync + sólo `SetWindowPos` cuando el placement cambia + `dt` acotado a 0,25 s + relevo suave sólido→acrílico con `veil`).

## 6. Servicios de backend

### 6.1 Audio (`platform/audio.rs`)

- Un hilo COM MTA con `IMMDeviceEnumerator`.
- **Maestro:** cada `poll_ms` (200 ms por defecto) lee `IAudioEndpointVolume` del endpoint de salida predeterminado; los comandos se agrupan por frame (varias muescas de rueda = una escritura).
- **Detalles bajo demanda:** dispositivos y sesiones sólo se refrescan al abrir el mezclador (`SetDetailsActive(true)` + `RefreshDetails`), tras comandos que los modifican y, mientras el panel está abierto, cada ≥ 1 s.
- **Dispositivos:** `EnumAudioEndpoints` + `IMMDevice::OpenPropertyStore` + `PKEY_Device_FriendlyName` (con `PropVariantToStringAlloc` y `PropVariantClear`).
- **Cambiar predeterminado:** `CoCreateInstance(CLSID_CPolicyConfigClient)` y llamada directa al slot 13 de la vtable (`SetDefaultEndpoint`) para `eConsole`, `eMultimedia` y `eCommunications`. Es una API no documentada pero estable; cualquier error se publica en `AudioSnapshot.notice` y se muestra en el mezclador.
- **Sesiones:** `IAudioSessionManager2 → IAudioSessionEnumerator → IAudioSessionControl2`; se incluyen sesiones en estado `Active` con PID ≠ 0; volumen/mute con `ISimpleAudioVolume`; nombre = display name de la sesión o nombre del proceso.
- **Pausa:** si `paused` está activo, el worker sólo atiende `Shutdown`/cambios de configuración cada 200 ms y no sondea Core Audio.

### 6.2 Red (`platform/network.rs`)

- `GetIfTable2` aporta estado operativo, tipo, octetos y velocidad de enlace; `GetAdaptersAddresses(AF_INET, …)` aporta nombre, descripción, IPv4 y puerta de enlace; se cruzan por `IfIndex`.
- El tráfico se calcula por diferencias de `InOctets`/`OutOctets` respecto al muestreo anterior (mapa `if_index → (in, out, instante)`); se agrega en `download_bps`/`upload_bps` y se guarda por adaptador.
- `WlanOpenHandle`/`WlanEnumInterfaces`/`WlanQueryInterface(wlan_intf_opcode_current_connection)` obtienen la calidad de señal (0–100) de la interfaz Wi-Fi conectada. Si no hay Wi-Fi, la ruta no se usa.
- Se excluyen loopback y túneles; los adaptadores virtuales activos con IPv4 se muestran igualmente. El adaptador primario se elige por puerta de enlace y tipo (Ethernet > Wi-Fi > Otro).
- El worker respeta `paused` y publica sólo si el snapshot cambió.

### 6.3 Telemetría (`platform/telemetry.rs`)

- **CPU:** `GetSystemTimes` por diferencias (`kernel` incluye `idle`).
- **RAM:** `GlobalMemoryStatusEx`.
- **GPU/VRAM:** consulta PDH con contadores en inglés (`PdhAddEnglishCounterW`): `\GPU Engine(*)\Utilization Percentage` (se toma el máximo de las instancias `engtype_3D`, o el máximo global si no hay) y `\GPU Adapter Memory(*)\Dedicated Usage` (suma de instancias, en GB). Se usa `PdhGetFormattedCounterArrayW` con buffer alineado propio; si los contadores no existen, los campos quedan en `None` y la UI muestra `—`.
- **Procesos:** `K32EnumProcesses`, `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|PROCESS_VM_READ)`, `GetProcessTimes`, `K32GetProcessMemoryInfo`, `QueryFullProcessImageNameW`. El % CPU se calcula por diferencias de tiempo de CPU entre muestras y se normaliza por el número de CPUs lógicas; se ordena por CPU y se desempata por memoria. Se muestrean cada `process_poll_ms` (2 s por defecto) y se reutiliza la lista entre medias para ahorrar CPU.
- **Finalizar proceso:** comando `KillProcess(pid)` → `OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess`. Se rechazan PID ≤ 4 y el propio PID; el resultado se publica en `TelemetrySnapshot.notice`.

### 6.4 Multimedia (`platform/media.rs`)

- Hilo propio con `windows::core::init_mta()` y WinRT: `GlobalSystemMediaTransportControlsSessionManager::RequestAsync()` una vez; en cada `poll_ms` se lee `GetCurrentSession()`, `GetPlaybackInfo()` y `TryGetMediaPropertiesAsync()` (título, artista/álbum-artista/subtítulo, álbum) más `SourceAppUserModelId`.
- Un ejecutor mínimo `block_on` sondea el `IAsyncOperation` cada 1 ms (sólo en el hilo de medios).
- Estados relevantes: `Playing`, `Paused`, `Opened`, `Changing`; en otro caso el snapshot queda vacío y el módulo se oculta.
- Comandos `PlayPause`, `Next`, `Previous` invocan `TryTogglePlayPauseAsync`, `TrySkipNextAsync`, `TrySkipPreviousAsync` y luego refrescan.
- Respeta `paused`.

### 6.5 Pantalla y perfiles

- `platform/display.rs`: `EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS)` lee el modo; `ChangeDisplaySettingsExW` con `CDS_TEST` valida antes de aplicar `CDS_UPDATEREGISTRY` con `DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY`. `refresh_hz = 0` no toca la pantalla.
- `app.rs::apply_profile` envía al worker de audio `SetDefaultDevice(Render|Capture, filtro)` y `SetVolume`, y aplica la tasa de refresco de forma síncrona (operación rara y rápida). `profile_index` recuerda el preset activo; otro clic cicla.
- El filtro de dispositivo casa primero por id exacto y luego por subcadena del nombre en minúsculas.

### 6.6 Detección de pantalla completa (`platform/foreground.rs`)

- `GetForegroundWindow()` debe pertenecer a otro proceso, no estar minimizada ni maximizada (`IsIconic`/`IsZoomed`) y su rectángulo debe cubrir el monitor (`MonitorFromWindow` + `GetMonitorInfoW`, tolerancia 2 px). Se excluyen clases del escritorio/shell (`Progman`, `WorkerW`, `Shell_TrayWnd`, `Shell_SecondaryTrayWnd`, `Windows.UI.Core.CoreWindow`).
- `app.rs::logic` se ejecuta también cuando la ventana está oculta (comportamiento de `eframe::App` en 0.38) y siempre antes de `ui`. Al entrar en pantalla completa: `paused = true`, se descarta el drawer, se oculta el acrílico y el overlay (`ShowWindow(SW_HIDE)`), y se programa la siguiente comprobación. Mientras `game_hidden`, `ui()` sale sin dibujar y `logic()` consume los eventos de hot zones sin abrir nada.
- Al salir: `paused = false`; en modo clásico se muestra el overlay, se recoloca con su panel (si estaba abierto), se sincroniza el acrílico y se envían `Refresh` a red/telemetría/medios/audio. En modo hot zones se permanece oculto hasta que el ratón vuelva a entrar en una zona.
- En modo hot zones oculto el hilo de UI no tiene temporizadores propios: duerme hasta que despierta el worker de hot zones (`request_repaint` al entrar en una zona), el watcher de configuración o el fin de una pausa. Por eso la comprobación de pantalla completa se hace al atender ese primer evento, antes de abrir el drawer: si hay una app a pantalla completa en primer plano, el evento se descarta y se entra en `game_hidden`.

### 6.7 Reloj, watcher y anclaje

- `schedule_next_frame` (sólo modo clásico) toma el mínimo entre: 2 s (anclaje), `fullscreen_check_ms`, debounce pendiente y próximo cambio visible del reloj (minuto o segundo según el formato). En modo hot zones con el drawer cerrado no se programa nada; con el drawer abierto lo hace `update_drawer`.
- El watcher vigila el directorio padre con `notify` y debounce de 180 ms (y despierta a egui con `request_repaint`); al aplicar configuración se actualizan intervalos de sondeo, tema, fuentes (sólo si cambian `font_body`/`font_display`), ventana, hot zones, acrílico y bandeja. Si el drawer está abierto se limita a pedir repintado para que el siguiente frame aplique la nueva configuración; si no, oculta overlay (hot zones) o recoloca la barra (clásico).
- `maintain_anchor` (sólo modo clásico) compara `GetWindowRect` con el objetivo (monitor + DPI + barra de tareas + `extra_height`) cada 2 s; si difiere, recoloca overlay y acrílico. El drawer recalcula su geometría en cada frame de `update_drawer`.

### 6.8 Acrílico nativo (`platform/win32.rs`)

- DWM no compone de forma fiable un system backdrop sobre un surface OpenGL. El material vive en una segunda ventana nativa sin GPU:
  - clase `TraypopAcrylicBackdrop`, `WS_POPUP`, `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE`;
  - `DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW`, `DwmExtendFrameIntoClientArea(-1)`, modo oscuro, esquinas DWM;
  - `WM_NCHITTEST → HTTRANSPARENT`, `WM_ERASEBKGND → 1`.
- El overlay eframe se mantiene justo encima (`SetWindowPos(material, hwnd_overlay, …)`) y cubre barra+panel (o el drawer completo); el overlay pinta el fondo con `acrylic_wash`. En modo clásico se reafirma en los primeros frames, en cada cambio de configuración/panel y cada 2 s. Con el drawer se sincroniza en cada frame cuando el estilo es `slide` (sin fundido); con `fade`/`slide_fade` el material se muestra y sincroniza a partir de `progress ≥ 0.6` y el relleno sólido del overlay se funde encima con `veil` (sección 5.2), evitando el salto brusco al acrílico.
- Si `acrylic = false`, la ventana auxiliar no se crea y el overlay usa alfa RGBA real con `panel_opacity`.
- El overlay lleva instalada una subclase (`SetWindowSubclass`) que reenvía `WM_NCACTIVATE` con `lParam = -1`: sin ella, al abrir el menú contextual nativo Windows 11 pinta la barra de título clásica («traypop») sobre la parte superior de la ventana.
- Visibilidad: en modo clásico el overlay está siempre visible; en modo hot zones nace oculto (`with_visible(false)` + `ShowWindow(SW_HIDE)`) y `apply_placement(..., show = true)` lo muestra al primer frame con `progress > 0`.

### 6.9 Cierre seguro y bandeja

| Vía | Mecanismo |
|---|---|
| Menú *Salir* | `tray.restore()` + `ViewportCommand::Close` → `on_exit` → `shutdown` → `Drop` |
| Cierre de ventana / sistema | `on_exit` y `Drop` |
| `panic` | hook que restaura la bandeja antes del hook por defecto (`panic = "unwind"`) |
| Ctrl+C / cierre de consola (debug) | `SetConsoleCtrlHandler`: `restore_tray()` + `PostMessageW(WM_CLOSE)` |
| Cinturón y tirantes | `main` restaura/limpia al volver de `run_native` |

`shutdown` también pone `paused = true`, oculta el acrílico y restaura la barra de tareas. `tray.rs` oculta únicamente ventanas de clase exacta `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` con `ShowWindow(SW_HIDE)` y las marca con `SetPropW("traypop.taskbar_hidden")`; `restore_tray()` borra la marca y hace `ShowWindow(SW_SHOW)` sólo si `IsWindow` y la clase siguen siendo las esperadas (nunca toca un HWND reciclado), es idempotente y se puede llamar desde el hook de panic y el manejador de consola. El `Drop` de `HotZoneService` envía `Shutdown` y hace `join` del hilo.

## 7. Contratos para ampliar

### Nueva box del drawer

1. Variante en `ModuleKind` (clave TOML, etiqueta y `ALL`) → aparece sola en Ajustes, en `dashboard_modules` y en `effective_modules`.
2. Altura en `drawer::box_height` y dibujo en `drawer::show_dashboard` (función `box_*` que recibe `painter`/`ui`, `rect` y `theme`); devolver acciones en `DashboardActions` si es interactiva.
3. `app.rs::apply_dashboard_actions` traduce esas acciones a comandos de backend.
4. Las alturas de `box_height` y `dashboard_content_height` determinan la altura del drawer; no hace falta tocar `update_drawer`.

### Nueva ficha de caja (doble clic)

1. Caso en `card_details::card_height` / `subtitle` y dibujo en `card_details::show`; devolver acciones en `CardActions` si es interactiva.
2. `app.rs::apply_card_actions` aplica los cambios y guarda el sidecar.
3. Si necesita datos activos extra (como el mezclador de Audio), activarlos al entrar en `DrawerScreen::Card(kind)` y desactivarlos en `deactivate_card_details`.

### Nuevo módulo de barra clásica

1. Variante en `ModuleKind` + reconocimiento en `module_kind`/`effective_modules` (el peso ya no se usa en el drawer).
2. `ui/modules/<nombre>.rs::show(...) -> bool/Acciones`; sólo egui/state/theme/widgets.
3. `app.rs::draw_bar` despacha la acción (abrir panel, enviar comando…).

### Nuevo panel clásico

1. `PanelKind` + altura + rama en `toggle_panel` (activar recursos) y `draw_panel` (despachar acciones).
2. `ui/panels/<nombre>.rs` con `show(ui, panel_rect, theme, estado) -> (close, Acciones)` usando `panels::shell`.
3. `toggle_panel`/`close_panel` ya se encargan de `reposition_window`.

### Nuevo servicio de backend

1. Snapshot en `state.rs`.
2. `platform/<servicio>.rs` con `spawn(ctx, …, paused) -> Servicio`, canales de comando/snapshot, `Drop` con `Shutdown` + `join`, y comprobación de `paused` (sin sondear ni pedir repintado).
3. `app.rs`: crear en `new`, drenar en `drain_services`, reenviar intervalos en `apply_config`, refrescar al salir de modo juego y al abrir su panel.

### Nuevo ajuste editable desde la UI

1. Campo en la sección correspondiente de `Config` + validación en `Config::validate` + clave comentada en `config.example.toml`.
2. Acción en `ui/settings.rs` (`SettingsActions`) y aplicación en `app.rs::apply_settings_actions`.
3. Si debe persistirse, añadirlo a `UiOverrides` y a `save_ui_overrides`/`apply_ui_overrides`.

## 8. Decisiones y compromisos

| Decisión | Motivo | Compromiso |
|---|---|---|
| `glow` en vez de `wgpu` | Menos deps, compilación más rápida, binario/RAM menores | Backdrop DWM directo no funciona sobre el surface; se usa ventana auxiliar |
| `eframe` sin features por defecto | Evita `accesskit`, `clipboard`, `wgpu`, `x11/wayland` | Portapapeles propio con Win32; sin accesibilidad automática de egui |
| Hilos por servicio con canales | UI nunca se bloquea con COM/PDH/WinRT | 5 hilos extra (incluido hot zones) + hilos del thread pool de WinRT; ~50 MB WS privado en clásico |
| Hot zones por sondeo `GetCursorPos` cada 25 ms | Sin hooks globales, sin ventanas ni inyección; trivial de pausar y reconfigurar | 40 lecturas/s de bajo coste mientras la app está oculta; resolución temporal de 25 ms (suficiente para `open_delay_ms = 80`) |
| Drawer único reutilizando el `HWND` de eframe | Sin ventanas nuevas ni otro contexto OpenGL; mismas reglas de acrílico y z-order | El panel debe caber en el área de trabajo; si el contenido excede la altura máxima, se desplaza con la rueda |
| Animación manual por `progress` | Control total de duración, curva, slide y fade sin dependencias ni bucle permanente | El acrílico nativo no puede fundirse por sí mismo: se muestra desde el 60 % y el relleno sólido se funde encima con `veil` |
| Ajustes de UI en sidecar `config.ui.toml` | No se reescribe el TOML principal (comentarios, claves no editables) | Mientras exista, sus secciones (`ui`, `tray`, `window.hide_tray`, `cards`, `clock`, `hotzones`, `animation`, `drawer`, `media`, `telemetry`, `modules`) tienen prioridad sobre el TOML principal; hay que borrarlo para volver a controlarlas sólo desde `config.toml` |
| `Only traypop` ocultando la barra completa (`Shell_TrayWnd`) con `ShowWindow` | En Windows 11 la bandeja es XAML y `ShowWindow(TrayNotifyWnd)` no la oculta; recortar la región deja la barra cortada con restos de widgets; ocultar toda la barra es limpio y reversible sin inyectar en Explorer | Desaparecen también Inicio/búsqueda/apps mientras el modo está activo (se recuperan al salir o cambiar de modo); depende del layout estándar de la barra; un kill deja la marca hasta el siguiente arranque (que restaura) o un reinicio de Explorer |
| Repintado continuo durante la animación (vsync) | Ritmo de frame del monitor sin temporizador de 16 ms; ~64 fps efectivos frente a ~32 fps con `request_repaint_after(16 ms)` | Sólo mientras dura la animación (≤ 2 s); al terminar se vuelve al repintado bajo demanda |
| `tr(lang, es, en)` en el punto de uso, sin tablas | Cero dependencias, cero claves huérfanas; los textos quedan junto a su widget | Las cadenas se traducen manualmente en cada archivo; `Auto` sólo distingue español vs. resto (inglés) |
| Pin como estado global en `[drawer] pinned` | Un único interruptor persistente en el sidecar; coherente entre zonas | No hay pin por zona; el pin no impide que la X o el modo juego cierren el panel |
| Inicio con Windows en la app (`HKCU\...\Run\traypop`) | Funciona igual instalado o portable y se refleja en Ajustes; el instalador ya no crea acceso directo de Inicio | Si se mueve el exe portable, hay que reactivarlo; el desinstalador borra el valor |
| Autocierre sólo en Dashboard abierto por zona y sin pin | Evita que Ajustes o un panel abierto desde el menú se cierren mientras se configuran | En Ajustes hay que cerrar con la X o *Volver*; si se vuelve al Dashboard, el autocierre se reanuda (si no está anclado) |
| Subclase `WM_NCACTIVATE` con `lParam = -1` | Evita la barra de título clásica que Windows 11 pinta al abrir el menú nativo sobre una ventana sin marco | Depende de `SetWindowSubclass` (comctl32, ya cargado por el sistema); sólo afecta a ese mensaje |
| `IPolicyConfig` por vtable | Única forma práctica de cambiar el endpoint predeterminado | API no documentada; errores controlados y visibles |
| PDH en inglés | Uso/VRAM de GPU sin DXGI/NVML | Sin temperatura GPU; en equipos sin contadores GPU se muestra `—` |
| Detección fullscreen por rectángulo + `IsZoomed` | Sin dependencias; cubre juegos y vídeo F11 | Una ventana maximizada normal no oculta el widget; UWP `CoreWindow` se excluye |
| Paneles clásicos sin scroll | Menos código y todo dentro de una ventana | Listas largas muestran sólo lo que cabe (el drawer sí tiene scroll) |
| `block_on` por sondeo de 1 ms en SMTC | Evita añadir un executor | Sólo en el hilo de medios; coste despreciable frente al poll de 1 s |

## 9. Verificación

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` limpios.
- **33 tests unitarios**: configuración/plantilla/validación/perfiles/módulos/colores, `[hotzones]`/`[animation]` (rangos y valores), `[ui] language` y `[tray] mode` con resolución `Auto`/`Es`/`En`, etiquetas traducidas de zonas/módulos/estilos, round-trip del sidecar de UI (incluidos `language`, `tray`, `window.hide_tray` y `pinned`) sobre el TOML principal sin modificarlo, sidecar inválido rechazado sin corromper la base, sidecar sólo con `[tray]` que conserva el idioma del principal, geometría de las 6 zonas del croquis y escalado DPI, áreas degeneradas, pertenencia punto-rectángulo, coincidencia exacta de clases de barra de tareas (`Shell_TrayWnd` / `Shell_SecondaryTrayWnd`), idioma del sistema Windows, coincidencia de la ruta de autoarranque, formatos de reloj, títulos de mes en español e inglés, alpha del tema, `AudioSnapshot`, colocación/DPI/crecimiento de panel, calendario (días/meses), consulta de modo actual y bandeja idempotente.
- Pruebas de integración manuales (release y debug) descritas en [`README.md`](../README.md#verification-performed).
- Métricas de release en [`README.md`](../README.md#measured-performance).
