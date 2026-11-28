#!/usr/bin/env bash
# Download and install the latest Photo Coverage release into /Applications.
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]] || [[ "$(uname -m)" != "arm64" ]]; then
  echo "Photo Coverage currently supports macOS on Apple Silicon (M1-M4) only." >&2
  exit 1
fi

REPO="ToheiW/photo-coverage"
APP_NAME="Photo Coverage"
ASSET_NAME="Photo-Coverage-aarch64.app.tar.gz"
DOWNLOAD_URL="https://github.com/${REPO}/releases/latest/download/${ASSET_NAME}"
DEST_APP="/Applications/${APP_NAME}.app"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "==> Downloading ${APP_NAME}..."
curl -fL --progress-bar "$DOWNLOAD_URL" -o "${TMP_DIR}/${ASSET_NAME}"

echo "==> Extracting app bundle..."
tar -xzf "${TMP_DIR}/${ASSET_NAME}" -C "$TMP_DIR"

SOURCE_APP="${TMP_DIR}/${APP_NAME}.app"
if [[ ! -d "$SOURCE_APP" ]]; then
  echo "Download succeeded, but ${APP_NAME}.app was not found inside the archive." >&2
  exit 1
fi

echo "==> Quitting any running copy..."
osascript -e "tell application \"${APP_NAME}\" to quit" >/dev/null 2>&1 || true
sleep 1

echo "==> Installing to ${DEST_APP}..."
if [[ -w /Applications ]] && [[ ! -e "$DEST_APP" || -w "$DEST_APP" ]]; then
  rm -rf "$DEST_APP"
  ditto "$SOURCE_APP" "$DEST_APP"
  xattr -dr com.apple.quarantine "$DEST_APP" >/dev/null 2>&1 || true
else
  if [[ ! -r /dev/tty ]]; then
    echo "/Applications requires admin rights, and no interactive terminal is available for sudo." >&2
    exit 1
  fi
  echo "    /Applications needs admin rights; enter your Mac password if prompted."
  sudo -v </dev/tty
  sudo rm -rf "$DEST_APP"
  sudo ditto "$SOURCE_APP" "$DEST_APP"
  sudo xattr -dr com.apple.quarantine "$DEST_APP" >/dev/null 2>&1 || true
fi

echo "==> Registering with Spotlight and Launch Services..."
mdimport "$DEST_APP" >/dev/null 2>&1 || true
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister \
  -f "$DEST_APP" >/dev/null 2>&1 || true

echo "==> Opening ${APP_NAME}..."
open -a "$DEST_APP"

echo "==> Installed ${DEST_APP}."
