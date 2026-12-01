#!/bin/bash
set -euo pipefail
PACKAGE_DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
APP_SOURCE="$PACKAGE_DIR/Chime.app"
test "$(uname -m)" = x86_64 || { echo 'This package requires an Intel Mac.' >&2; exit 1; }
test "$(sw_vers -productVersion | cut -d. -f1)" -ge 15
test "$(lipo -archs "$APP_SOURCE/Contents/MacOS/Chime")" = x86_64
codesign --verify --deep --strict "$APP_SOURCE"
USER_IME_DIR="$HOME/Library/Input Methods"
USER_DATA_DIR="$HOME/Library/Application Support/Chime"
MODEL_SHA=aa8b4e8a09bb1de84b7e0352e6f1116fffdfcbe24580518598a9153bc60d0bae
mkdir -p "$USER_IME_DIR" "$USER_DATA_DIR"
if ! printf '%s  %s\n' "$MODEL_SHA" "$USER_DATA_DIR/neural/model.safetensors" | shasum -a 256 -c - >/dev/null 2>&1; then
  bash "$PACKAGE_DIR/fetch-model.command"
  if [ -d "$USER_DATA_DIR/neural" ]; then
    mv "$USER_DATA_DIR/neural" "$USER_DATA_DIR/neural.backup-$(date +%Y%m%d%H%M%S)"
  fi
  ditto "$PACKAGE_DIR/model-download/neural" "$USER_DATA_DIR/neural"
fi
CONFIG="$USER_DATA_DIR/config.toml"
if [ -f "$CONFIG" ]; then
  cp -p "$CONFIG" "$CONFIG.backup-$(date +%Y%m%d%H%M%S)"
  if grep -qE '^auto_check_updates[[:space:]]*=' "$CONFIG"; then
    sed -i '' -E 's/^auto_check_updates[[:space:]]*=.*/auto_check_updates = true/' "$CONFIG"
  else
    TEMP_CONFIG="$(mktemp "$USER_DATA_DIR/config.XXXXXX")"
    printf 'auto_check_updates = true\n' > "$TEMP_CONFIG"
    cat "$CONFIG" >> "$TEMP_CONFIG"
    mv "$TEMP_CONFIG" "$CONFIG"
  fi
else
  cat > "$CONFIG" <<'CONFIG'
auto_check_updates = true
neural_ghost_tab = false
smart_punct_ghost = false
tier2_enabled = false

[voice]
enabled = false
CONFIG
fi
STAGED_APP="$USER_IME_DIR/.Chime-intel-staging-$(date +%Y%m%d%H%M%S).app"
ditto "$APP_SOURCE" "$STAGED_APP"
BACKUP="$USER_IME_DIR/Chime.app.backup-$(date +%Y%m%d%H%M%S)"
if [ -d "$USER_IME_DIR/Chime.app" ]; then mv "$USER_IME_DIR/Chime.app" "$BACKUP"; fi
if ! mv "$STAGED_APP" "$USER_IME_DIR/Chime.app"; then
  if [ -d "$BACKUP" ]; then mv "$BACKUP" "$USER_IME_DIR/Chime.app"; fi
  exit 1
fi
"/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister" -f "$USER_IME_DIR/Chime.app"
open -g -a "$USER_IME_DIR/Chime.app" --args --register
printf '%s\n' 'Installed Intel build. Future app updates use signed lzq420241/chime Intel Releases only.' \
  'If upgrading a running input method, switch away from Chime and log out/in to load the new version.'
