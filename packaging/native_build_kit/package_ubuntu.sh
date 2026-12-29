#!/usr/bin/env bash
set -euo pipefail
VERSION="${1:-0.1.0-alpha.0}"
OUT="dist"
mkdir -p "$OUT"
bash packaging/linux/build_deb.sh "$VERSION"
bash packaging/linux/build_portable_tarball.sh "$VERSION"
echo "Packaged Ubuntu artifacts into $OUT/"
