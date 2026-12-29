#!/usr/bin/env bash
# scanCAD by Nexvora — Ubuntu x64 Portable tarball packager
# Run on a native Ubuntu 22.04/24.04 runner AFTER `cargo build --release --workspace`.
# Excludes AI Studio Node.js container preview shim (`package.json`, `scripts/preview_status.mjs`).
set -euo pipefail

VERSION="${1:-0.1.0-dev}"
TARGET_DIR="${TARGET_DIR:-target/release}"
OUT_DIR="${OUT_DIR:-dist}"
STAGE_NAME="scanCAD-${VERSION}-linux-x86_64-portable"
STAGE_PATH="${OUT_DIR}/${STAGE_NAME}"
TAR_PATH="${STAGE_PATH}.tar.gz"

if [[ ! -x "${TARGET_DIR}/scancad" ]]; then
  echo "error: missing ${TARGET_DIR}/scancad — run 'cargo build --release --workspace' first." >&2
  exit 1
fi

rm -rf "${STAGE_PATH}"
mkdir -p "${STAGE_PATH}/bin" "${STAGE_PATH}/share/doc/scancad"

cp "${TARGET_DIR}/scancad" "${STAGE_PATH}/bin/"
if [[ -x "${TARGET_DIR}/scancad-desktop" ]]; then
  cp "${TARGET_DIR}/scancad-desktop" "${STAGE_PATH}/bin/"
fi

for f in LICENSE NOTICE AUTHORS TRADEMARKS.md THIRD_PARTY_NOTICES.md INSTALL.md README.md BRANDING.md; do
  if [[ -f "$f" ]]; then
    cp "$f" "${STAGE_PATH}/share/doc/scancad/"
  fi
done

if [[ -f "qa/manual/OPTITEX_PDS25_WORKSHEET.md" ]]; then
  cp "qa/manual/OPTITEX_PDS25_WORKSHEET.md" "${STAGE_PATH}/share/doc/scancad/"
fi

tar -czf "${TAR_PATH}" -C "${OUT_DIR}" "${STAGE_NAME}"
echo "OK: Packaged portable Ubuntu archive at ${TAR_PATH}"
echo "NOTICE: Archive remains PREVIEW/DRAFT until native compilation, hardware tests, metrology, and Optitex PDS 25 verification pass."
