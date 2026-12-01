#!/bin/bash
set -euo pipefail
PACKAGE_DIR="${CHIME_PACKAGE_DIR:-$(cd -- "$(dirname -- "$0")" && pwd)}"
mkdir -p "$PACKAGE_DIR"
cd "$PACKAGE_DIR"
mkdir -p model-download
curl --fail --location --retry 2 --connect-timeout 20 --continue-at - \
  --output model-download/chime-base-model-v0.17.1.zip \
  https://github.com/tyrchen/chime/releases/download/v0.19.2/chime-base-model-v0.17.1.zip
printf '%s\n' 'c7650720d57af1e1dbc5247748af73954e31623a0a8da7294135a6cf3e9e78dd  model-download/chime-base-model-v0.17.1.zip' | shasum -a 256 -c -
ditto -x -k model-download/chime-base-model-v0.17.1.zip model-download
