# Listo

App de bandeja para Windows que, en LoL, **acepta la partida, banea y elige campeón por ti** y pone las **runas recomendadas**. Pensada para cuando te alejas de la PC mientras buscas partida.

Descarga: [rickcbz.github.io/Listo](https://rickcbz.github.io/Listo/) · [TikTok](https://www.tiktok.com/@listo.app.lol) · [Instagram](https://www.instagram.com/listoapplol/) · [YouTube](https://www.youtube.com/@ListoAppLoL) · [Facebook](https://www.facebook.com/ListoAppLol)

- **Liviana.** Con LoL cerrado solo espera a que aparezca el archivo `lockfile` del cliente: no sondea y no gasta CPU. La ventana de ajustes solo existe mientras la tienes abierta.
- **Tú decides.** Marca tu campeón apenas te toca y **solo lo bloquea cuando quedan 5 s**. Si cambiaste el campeón a mano, bloquea el tuyo.
- **No toca tus runas.** Solo edita la página llamada **«Listo»**. Si tienes todas las páginas ocupadas, renombra una a «Listo».
- **No inyecta nada.** Usa la API local del cliente (LCU), igual que otras apps conocidas. No lee ni modifica el juego.

## Uso

1. Descarga `Listo_x.y.z_x64-setup.exe` desde [Releases](https://github.com/RickCBz/Listo/releases/latest) y ábrelo. Si Windows muestra «Windows protegió tu PC», haz clic en **Más información** → **Ejecutar de todas formas**. Ese aviso de SmartScreen aparece porque el instalador todavía no tiene firma de código.
2. Abre Listo; aparece un icono en la bandeja. Gris: esperando a LoL. Verde: conectado. Ámbar: en pausa.
3. En **Campeones**, elige hasta 3 bans y 3 picks por rol, en orden de preferencia. Para cambiar el orden, arrastra un campeón a otra posición de su lista (o selecciónalo con Tab y usa ← y →). La lista **Todos** es el respaldo de cualquier rol y también se usa en partidas a ciegas.
4. Clic derecho en el icono → **Pausar** cuando quieras jugar a mano.
5. En **Opciones** eliges el idioma (español, inglés o portugués) y el tamaño de la ventana (pequeña, mediana o grande). La primera vez Listo usa el idioma de Windows si lo tiene y elige el tamaño según tu pantalla.

## Desarrollo

Requisitos: Node 22, Rust estable y Visual Studio Build Tools (C++).

```powershell
npm install
npm run tauri dev      # app en modo desarrollo
cd src-tauri; cargo test   # pruebas de la lógica de selección
npm run tauri build    # instalador NSIS en src-tauri/target/release/bundle
```

- [src-tauri/src/autopilot.rs](src-tauri/src/autopilot.rs): decisiones (qué banear o elegir, cuándo bloquear, runas). Funciones puras con pruebas.
- [src-tauri/src/lcu.rs](src-tauri/src/lcu.rs): conexión con el cliente (lockfile, WebSocket y REST).
- [src-tauri/src/platform](src-tauri/src/platform): dónde está el cliente y cómo saber si sigue abierto, en Windows, macOS y Linux. Para compilar en cada sistema, mira [docs/multiplataforma.md](docs/multiplataforma.md).
- [src-tauri/src/lib.rs](src-tauri/src/lib.rs): bandeja, ventana, inicio con el sistema y configuración.
- [src/app](src/app): pantalla de ajustes (Angular).
- [site](site): página de descarga, publicada en GitHub Pages.

## Publicar una versión

1. Sube la versión en `package.json` (la app la toma de ahí).
2. Agrega su sección en [CHANGELOG.md](CHANGELOG.md), por ejemplo `## [0.2.0] - 2026-12-20`, con lo agregado y lo arreglado. Es el texto que se publica en el release; sin ella, el workflow falla.
3. Haz commit y crea la etiqueta: `git tag v0.2.0` y `git push --follow-tags`.
4. El workflow [release.yml](.github/workflows/release.yml) compila el instalador, lo firma para el actualizador y publica el release con `latest.json`. Las apps instaladas ven la versión nueva en el pie de la ventana y se actualizan con un clic.

Requiere dos secretos en el repositorio: `TAURI_SIGNING_PRIVATE_KEY` (contenido de la clave privada) y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. La clave pública va en `plugins.updater.pubkey` de [tauri.conf.json](src-tauri/tauri.conf.json). Si pierdes la clave privada, las apps instaladas ya no podrán actualizarse solas.

Si además están configurados el secreto `SIGNPATH_API_TOKEN` y la variable `SIGNPATH_ORGANIZATION_ID`, el instalador se firma con SignPath antes de publicarse. Si no están, se publica sin firma de Windows, como hasta ahora. Los pasos están en [docs/firma-de-codigo.md](docs/firma-de-codigo.md).

## Firma de código

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Autores y revisores (*committers and reviewers*): [RickCBz](https://github.com/RickCBz)
- Aprueba cada firma (*approvers*): [RickCBz](https://github.com/RickCBz)
- Solo se firman los instaladores que compila [release.yml](.github/workflows/release.yml) en GitHub Actions a partir del código de este repositorio.

### Privacidad

Listo no envía datos personales ni de uso. Solo se conecta a:

- el cliente del juego en tu propia PC (`127.0.0.1`), para aceptar, banear y elegir;
- GitHub, para buscar actualizaciones;
- `ddragon.leagueoflegends.com`, el CDN público de Riot, para mostrar las imágenes de los campeones.

El botón «Apoyar» abre Ko-fi en tu navegador solo cuando haces clic.

*Privacy: Listo only connects to the game client on your own PC, to GitHub to check for updates, and to Riot's public Data Dragon CDN for champion images. It sends no personal or usage data.*

## Avisos

- La API local del cliente no es oficial: Riot puede cambiarla sin aviso.
- Riot no permite apps que usen la API del cliente a jugadores de Corea.
- Banear y elegir automáticamente es una zona gris de la política de Riot (*"Products should not remove game decisions"*). Por eso Listo solo bloquea al final del turno y respeta tu elección manual. Úsalo bajo tu responsabilidad.

## Licencia

[MIT](LICENSE).

Listo isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
