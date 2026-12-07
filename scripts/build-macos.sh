#!/usr/bin/env bash
# Compila Listo.app y el .dmg.
# Uso: scripts/build-macos.sh [--target universal-apple-darwin]
set -eo pipefail
cd "$(dirname "$0")/.."

if ! xcode-select -p >/dev/null 2>&1; then
  echo "Faltan las Command Line Tools de Xcode: xcode-select --install"
  exit 1
fi

args=("$@")
# Sin la clave del actualizador se compila igual, solo sin los archivos firmados para él.
[ -n "$TAURI_SIGNING_PRIVATE_KEY" ] || args+=(--config "$PWD/scripts/no-updater.conf.json")

npm ci
nice -n 10 npm run tauri build -- "${args[@]}"
echo "Listo: src-tauri/target/.../release/bundle/macos y bundle/dmg"
