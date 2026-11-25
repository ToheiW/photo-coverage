#!/usr/bin/env bash
# Build the release app and install it into /Applications so it appears in
# Spotlight, Launchpad and the Dock like any other app.
set -euo pipefail

cd "$(dirname "$0")"

APP_NAME="Photo Coverage"
SOURCE_APP="src-tauri/target/release/bundle/macos/${APP_NAME}.app"
DEST_APP="/Applications/${APP_NAME}.app"

if ! command -v cargo >/dev/null 2>&1 && [[ -f "$HOME/.cargo/env" ]]; then
  # Cargo is often missing from a non-login shell's PATH.
  source "$HOME/.cargo/env"
fi

if [[ ! -d node_modules ]]; then
  echo "==> Installing JavaScript dependencies"
  npm install
fi

echo "==> Building the release app (the first build can take a few minutes)"
npm run tauri build -- --bundles app

if [[ ! -d "$SOURCE_APP" ]]; then
  echo "Build finished but ${SOURCE_APP} was not found." >&2
  exit 1
fi

echo "==> Quitting any running copy"
osascript -e "tell application \"${APP_NAME}\" to quit" >/dev/null 2>&1 || true

echo "==> Installing to ${DEST_APP}"
if [[ -w /Applications ]]; then
  rm -rf "$DEST_APP"
  ditto "$SOURCE_APP" "$DEST_APP"
else
  echo "    /Applications needs admin rights; you may be asked for your password."
  sudo rm -rf "$DEST_APP"
  sudo ditto "$SOURCE_APP" "$DEST_APP"
fi

echo "==> Registering the app with Spotlight and Launch Services"
mdimport "$DEST_APP" >/dev/null 2>&1 || true
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister \
  -f "$DEST_APP" >/dev/null 2>&1 || true

echo "==> Installed ${DEST_APP}"
echo "    Press ⌘Space and type \"${APP_NAME}\" to open it."
