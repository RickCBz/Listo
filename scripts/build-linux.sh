#!/usr/bin/env bash
# Compila el AppImage y el .deb.
# Uso: scripts/build-linux.sh
set -eo pipefail
cd "$(dirname "$0")/.."

if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  echo "Faltan librerías del sistema. En Debian/Ubuntu:"
  echo "  sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev build-essential curl wget file pkg-config"
  exit 1
fi

args=("$@")
# Sin la clave del actualizador se compila igual, solo sin los archivos firmados para él.
[ -n "$TAURI_SIGNING_PRIVATE_KEY" ] || args+=(--config "$PWD/scripts/no-updater.conf.json")

npm ci
nice -n 10 npm run tauri build -- "${args[@]}"
echo "Listo: src-tauri/target/release/bundle/appimage y bundle/deb"
