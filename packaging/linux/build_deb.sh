#!/usr/bin/env bash
set -euo pipefail

# scanCAD by Nexvora — Ubuntu amd64 .deb packager (22.04 baseline / 24.04 compatible)
# Run AFTER `cargo build --locked --release -p scancad-cli -p scancad-desktop --features gui-eframe`.
# Never bundles Node.js, package.json, or scripts/preview_status.mjs.

TARGET_DIR="${TARGET_DIR:-target/release}"
OUT_DIR="${OUT_DIR:-dist}"
VERSION="${1:-0.1.0-alpha.0}"

if [[ ! -x "${TARGET_DIR}/scancad" ]]; then
  echo "error: missing ${TARGET_DIR}/scancad — build release binaries first." >&2
  exit 1
fi

STAGE="$(mktemp -d)"
chmod 0755 "$STAGE"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$OUT_DIR"
mkdir -p "$STAGE/DEBIAN"
mkdir -p "$STAGE/usr/local/bin"
mkdir -p "$STAGE/usr/share/doc/scancad"
mkdir -p "$STAGE/usr/share/applications"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: scancad
Version: ${VERSION}
Section: graphics
Priority: optional
Architecture: amd64
Depends: libc6, libgcc-s1
Recommends: libgl1, libx11-6, libxkbcommon0, libwayland-client0
Maintainer: Nexvora <legal-pending-confirmation>
Description: scanCAD by Nexvora — offline native textile pattern digitizer (preview)
 Native Rust CLI and eframe 0.38.1 / egui 0.38.1 desktop shell preview for
 calibrated textile pattern digitizing and draft apparel DXF (AAMA/ASTM) exchange.
 Preview only: live display verification, OpenCV 4.x, UVC hardware, physical
 metrology, and Optitex PDS 25 import remain subject to local qualification.
EOF

cp "${TARGET_DIR}/scancad" "$STAGE/usr/local/bin/scancad"
chmod 0755 "$STAGE/usr/local/bin/scancad"
if [[ -f "${TARGET_DIR}/scancad-desktop" ]]; then
  cp "${TARGET_DIR}/scancad-desktop" "$STAGE/usr/local/bin/scancad-desktop"
  chmod 0755 "$STAGE/usr/local/bin/scancad-desktop"
fi
for f in LICENSE NOTICE AUTHORS TRADEMARKS.md THIRD_PARTY_NOTICES.md INSTALL.md README.md BRANDING.md; do
  if [[ -f "$f" ]]; then
    cp "$f" "$STAGE/usr/share/doc/scancad/"
  fi
done
if [[ -f qa/manual/OPTITEX_PDS25_WORKSHEET.md ]]; then
  cp qa/manual/OPTITEX_PDS25_WORKSHEET.md "$STAGE/usr/share/doc/scancad/"
fi

cat > "$STAGE/usr/share/applications/scancad.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=scanCAD
Comment=scanCAD by Nexvora — Textile Pattern Digitizer (eframe GUI Preview)
Exec=/usr/local/bin/scancad-desktop
Terminal=false
Categories=Graphics;Engineering;
EOF

DEB_PATH="${OUT_DIR}/scancad_${VERSION}_amd64.deb"
dpkg-deb --root-owner-group --build "$STAGE" "$DEB_PATH"
echo "Built ${DEB_PATH} (TARGET_DIR=${TARGET_DIR}; verify SHA256SUMS and install/uninstall smoke locally)"
