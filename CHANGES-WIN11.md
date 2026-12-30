# Tinydroid — Edición Windows 11 (Cambios personalizados)

> **Autoría de estas modificaciones:** Todos los cambios documentados en este documento fueron realizados por **Antigravity** (asistente de IA basado en **Gemini Helium**) a solicitud de **@Danielperfull-00**, sobre el proyecto original **[zhinea/tinydroid](https://github.com/zhinea/tinydroid)** (`v0.11.5`).
>
> **Licencia y créditos:** Este repositorio es un fork personal no comercial que conserva intactos [`LICENSE`](LICENSE) (**PolyForm Noncommercial License 1.0.0**) y [`NOTICE`](NOTICE) del proyecto original (*Copyright The Tinydroid Authors*).

---

## Resumen de cambios

### 1. Redimensionado dinámico real de Android en vivo
- **`core/src/fw/view.rs`**, **`core/src/fw/os.rs`**, **`core/src/machine.rs`**, **`java/tinydroid/Sys.java`**, **`java/tinydroid/Wm.java`**
  - Añadido `resize(w, h)` nativo y en el framework Java (`Sys.resize`, `Wm.resize`) para cambiar la resolución lógica de Android en caliente sin forzar rotación.
  - Actualiza `Sys.display()`, `Boot.turned()`, `Misc.Display.changed()`, `Atm.get().follow(true)` y las ventanas activas (`relayout`).
  - Límites seguros y pares (`320–3840 × 320–2160`) para compatibilidad de renderizado y códecs.
- **`host/src/win/window.rs`**, **`host/src/main.rs`**
  - Al arrastrar bordes (con *debounce* de `120 ms` en vivo y ajuste exacto al soltar `WM_EXITSIZEMOVE`), maximizar o restaurar, Android se adapta al 100% de la ventana sin barras negras.
  - Toggle **Tamaño dinámico (`Ctrl+Shift+D`)** para alternar entre modo libre y proporción fija de teléfono.
  - **Pantalla completa (`F11`) corregida:** ahora redimensiona la resolución real de Android al tamaño completo del monitor (auto-ocultando la barra superior y restaurando el tamaño anterior al salir).

### 2. Ventana sin marco nativa de Windows 11
- **`host/src/win/window.rs`**, **`host/src/win/api.rs`**
  - Eliminada la barra inferior y el marco/botones nativos duplicados (`STYLE = 0x8207_0000`, `WM_NCCALCSIZE`, `WM_NCPAINT = 0`, `WM_NCACTIVATE = 1`).
  - Esquinas redondeadas y sombra nativa de Windows 11 mediante `DwmSetWindowAttribute` y `DwmExtendFrameIntoClientArea`.
  - **Sigue el tema real de Windows** leyendo `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` (y reacciona en vivo a `WM_SETTINGCHANGE`):
    - Oscuro: `#2B2B2B` (altura compacta de `32 dp`, hover `#3D3D3D`).
    - Claro: `#F3F3F3` (hover `#E5E5E5`).
    - Cerrar con hover rojo nativo `#C42B1C`.
  - **Distribución limpia tipo Phone Link / Windows 11** usando `Segoe Fluent Icons` (con fallback a `Segoe MDL2 Assets`) y `Segoe UI` centrado verticalmente (`DT_VCENTER`):
    - Izquierda: **`←` Atrás**, **icono real y nombre de la app en curso**.
    - Derecha: **cambio rápido de apps (`Ctrl+Tab`)**, menú **`⋯`**, **Minimizar**, **Maximizar/Restaurar**, **Cerrar**.
  - Arrastre nativo, redimensionado desde bordes/esquinas (`WM_NCHITTEST`), doble clic para maximizar.

### 3. Icono y nombre real de la app + Cambio rápido de apps
- **`java/tinydroid/Wm.java`**, **`java/tinydroid/Atm.java`**, **`host/src/main.rs`**, **`host/src/win/window.rs`**
  - `Wm.reportApp()` renderiza el icono de la app abierta a `32×32` BGRA premultiplicado y envía nombre + icono al host (`Sys.host("app ...")`), dibujado con `AlphaBlend`.
  - Botón de **cambio rápido de apps** (`Ctrl+Tab`) en la barra superior que lee `storage\data\system\apps\*.txt` y permite saltar directo entre *Inicio* y cualquier app instalada.

### 4. Menú `⋯` en español y controles avanzados
- **Modos rápidos de ventana:**
  - **Modo Teléfono** (proporción real `9:19.5` escalada al alto del monitor, nunca cuadrado).
  - **Modo Tablet (`1024×768`)**.
  - **Modo Escritorio (`1280×720`)**.
  - Submenú *Otros tamaños* (`540×960`, `1600×900`, `1920×1080`).
- **Visualización / DPI en vivo (`core/src/fw/view.rs`, `core/src/fw/os.rs`, `java/tinydroid/Sys.java`, `Wm.java`):**
  - Presets `120`, `160`, `200`, `240`, `280`, `320`, `400`, `480` DPI.
  - Ajuste fino **`-10 DPI` / `+10 DPI`**.
  - Diálogo nativo **`DPI manual...`** (tema oscuro/claro automático, rango `120–640`).
- **Tamaño de texto en vivo (`java/tinydroid/Boot.java`, `Wm.java`):**
  - Control real de `Configuration.fontScale`: `75%`, `85%`, `100%`, `115%`, `130%`, `150%`, `175%`.
- **Modo oscuro de Android (`UI_MODE_NIGHT_YES`):** activado automáticamente siguiendo el tema de Windows al arrancar y alternable desde el menú **`⋯`**.
- **Siempre encima** (*Always on top*), **Captura de pantalla (`Ctrl+Shift+S`)** (guarda PNG en `Pictures\Tinydroid` y copia `CF_DIB` al portapapeles), **FPS**, **Modo juego**, **Red**, **Mostrar FPS (`F10`)**.
- **Notificaciones de escritorio** básicas en Windows (`java/tinydroid/Notes.java` → `Shell_NotifyIconW`).
- **Estadísticas desactivadas por defecto** (`tally::off()` en `host/src/main.rs`).

### 5. Persistencia de estado de la ventana
- Guarda y restaura automáticamente desde `storage\`:
  - `window.size` (resolución/tamaño de ventana)
  - `window.pos` (posición en pantalla, acotada al monitor visible)
  - `window.dpi` (corregido bug donde `w::fit()` sobrescribía el DPI guardado)
  - `window.font` (escala de texto)
  - `window.free`, `window.night`, `window.pin`

### 6. Nuevo launcher `home.apk` y traducción al español
- **`apps/home/src/id/tinydroid/home/Home.java`**:
  - Interfaz moderna adaptable a **modo oscuro y claro**, degradado limpio (sin nubes), iconos redondeados y cuadrícula adaptable (`2–7` columnas según el ancho).
  - Reloj corregido (`HH:mm` / `h:mm`, sin truncado `10:16..`), fecha capitalizada y textos en español.
  - Barra de RAM compacta (`RAM del sistema · límite 50 MB`).
  - Eliminado el aviso emergente de telemetría al inicio (telemetría desactivada por defecto).
- **`lang/es.txt`**: traducción al español para la interfaz principal de Tinydroid (cargada automáticamente por `core/build.rs`).

---

## Compilación
Compilado de forma cruzada desde Debian 13 (`x86_64`) usando `cargo zigbuild --profile quick -p tinydroid --no-default-features --target x86_64-pc-windows-gnu`, `javac --release 8`, `d8`, `aapt2`, `zipalign` y `apksigner`.

## Archivos modificados / añadidos
- `apps/home/src/id/tinydroid/home/Home.java`
- `core/src/fw/os.rs`
- `core/src/fw/view.rs`
- `core/src/machine.rs`
- `host/src/main.rs`
- `host/src/win/api.rs`
- `host/src/win/window.rs`
- `java/tinydroid/Atm.java`
- `java/tinydroid/Boot.java`
- `java/tinydroid/Notes.java`
- `java/tinydroid/Sys.java`
- `java/tinydroid/Wm.java`
- `lang/es.txt` *(nuevo)*
- `CHANGES-WIN11.md` *(nuevo)*
