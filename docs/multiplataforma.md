# Compilar y probar en Windows, macOS y Linux

## Qué cambia en cada sistema

- [src-tauri/src/platform](../src-tauri/src/platform): un archivo por sistema (`windows.rs`, `macos.rs`, `linux.rs`). Cada uno dice dónde buscar el `lockfile` del cliente y cómo saber si el cliente sigue abierto. Si quedó un `lockfile` de un cliente cerrado de golpe, se ignora hasta que el cliente lo reescriba.
- `src-tauri/tauri.<sistema>.conf.json`: formatos de instalador, íconos y lo que solo aplica a ese sistema. Al compilar en cada sistema, Tauri los mezcla solo con `tauri.conf.json`.
- `scripts/build-<sistema>`: compilan con prioridad baja. Si falta `TAURI_SIGNING_PRIVATE_KEY`, no generan los archivos del actualizador, así que se puede probar sin la clave.

| Sistema | Dónde busca el `lockfile` | Cómo sabe si el cliente sigue abierto | Instaladores |
|---|---|---|---|
| Windows | La ruta que guarda el instalador de Riot en `C:\ProgramData\Riot Games\Metadata\...`, si no `C:\Riot Games\League of Legends` | El pid del `lockfile` (`OpenProcess`) | NSIS `.exe` |
| macOS | La ruta de `/Users/Shared/Riot Games/Metadata/...`, si no `/Applications/League of Legends.app`; en los dos casos dentro de `Contents/LoL` | `ps -p <pid>` | `.app` y `.dmg` |
| Linux (mejor esfuerzo) | `drive_c/Riot Games/League of Legends` dentro de `$WINEPREFIX`, `~/Games/league-of-legends` (Lutris) o `~/.wine` | Busca `LeagueClient.exe` en `/proc`, porque con Wine el pid del `lockfile` es el de Windows | `.AppImage` y `.deb` |

Si la carpeta no aparece, elígela en **Ajustes → Carpeta de LoL**.

## Windows

Requisitos: Node 22, Rust estable y Visual Studio Build Tools (C++).

```powershell
.\scripts\build-windows.ps1
```

El instalador queda en `src-tauri\target\release\bundle\nsis\`.

## macOS

Requisitos: Command Line Tools de Xcode (`xcode-select --install`), Node 22 y Rust estable.

```bash
scripts/build-macos.sh
scripts/build-macos.sh --target universal-apple-darwin
```

- El primer comando compila para la arquitectura de tu Mac.
- El segundo sirve para Intel y Apple Silicon. Antes hay que ejecutar `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

Los archivos quedan en `src-tauri/target/release/bundle/` (con `--target`, en `src-tauri/target/universal-apple-darwin/release/bundle/`).

En macOS el identificador es `pe.listo.desktop` (está en `tauri.macos.conf.json`). El de siempre, `pe.listo.app`, termina en `.app`, y Finder mostraría la carpeta de datos como si fuera una aplicación. Windows y Linux siguen con `pe.listo.app`.

La app no está firmada ni notarizada, así que macOS la bloquea la primera vez. Para abrirla, haz clic derecho → **Abrir**, o ejecuta `xattr -dr com.apple.quarantine /Applications/Listo.app`.

## Linux

Requisitos: Node 22, Rust estable y estas librerías (Debian/Ubuntu):

```bash
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev build-essential curl wget file pkg-config
scripts/build-linux.sh
```

Los archivos quedan en `src-tauri/target/release/bundle/appimage/` y `.../deb/`.

Sobre la bandeja en Linux:
- Necesita un escritorio con soporte de AppIndicator. En GNOME, eso es la extensión «AppIndicator».
- El icono no recibe clics: cualquier clic abre el menú, y los ajustes se abren con **Abrir ajustes**.

## Cómo probar

1. Ejecuta `cd src-tauri; cargo test`. Prueba la lógica de selección y el código del sistema donde lo corres; en Windows también comprueba la detección del proceso.
2. Ejecuta `npm run tauri dev` y luego abre el cliente: el icono pasa de gris a verde. Al cerrar el cliente vuelve a gris.
3. En los ajustes, el campo **Carpeta de LoL** muestra la carpeta detectada como texto de ejemplo.

## Límites

- Solo se probó en Windows. El código de macOS y Linux compila y pasa sus pruebas como módulo aparte en Windows, pero nunca se ejecutó en esos sistemas.
- macOS: las rutas salen de la documentación de la comunidad sobre la API local del cliente. Falta confirmarlas en un Mac real.
- Linux: Riot no tiene cliente para Linux. Además, desde 2024 LoL exige Vanguard, que no funciona con Wine. Lo más probable es que hoy el juego no corra en Linux. Listo compila y se empaqueta, pero quizá no encuentre un cliente al que conectarse.
- El workflow de release solo compila Windows. Para publicar en macOS y Linux hay que agregar esos sistemas al workflow, para que `latest.json` incluya sus plataformas.
- En Windows no se agregó MSI. El actualizador ya trabaja con el instalador NSIS, y con dos instaladores una instalación NSIS podría actualizarse con un MSI.
