#!/usr/bin/env bash
set -euo pipefail

# scanCAD by Nexvora — Local Ubuntu 22.04/24.04 Native Qualification Runner
# Runs branding, pinned toolchain check, fmt, clippy, workspace + gui-eframe + OpenCV-gate
# tests, release builds, DXF self-audit + optional ezdxf validation, packaging, checksums,
# and optional .deb install/launch/uninstall smoke. Writes evidence under dist/qualification-evidence/.
#
# Optional env vars:
#   SCANCAD_VERSION=0.1.0-alpha.0
#   CARGO_BUILD_JOBS=1
#   SCANCAD_RUN_DEB_SMOKE=1    (requires sudo dpkg)
#   SCANCAD_EZDXF_PY=.venv-qa/bin/python

VERSION="${SCANCAD_VERSION:-0.1.0-alpha.0}"
EZDXF_PY="${SCANCAD_EZDXF_PY:-python3}"
EV_DIR="dist/qualification-evidence"
mkdir -p "${EV_DIR}"

echo "=== scanCAD by Nexvora — Ubuntu Local Qualification (${VERSION}) ==="
bash scripts/check_branding.sh | tee "${EV_DIR}/branding.txt"

if ! command -v rustc >/dev/null || ! command -v cargo >/dev/null; then
  echo "NOT_RUN: rustc/cargo not installed in this environment." | tee "${EV_DIR}/QUALIFICATION_STATUS.txt"
  exit 3
fi

{
  echo "date_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "os=$( (lsb_release -ds 2>/dev/null) || uname -a )"
  echo "kernel=$(uname -r)"
  echo "arch=$(uname -m)"
  rustc -Vv
  cargo -Vv
  rustfmt --version
  cargo clippy --version
} | tee "${EV_DIR}/env.txt"

cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p scancad-desktop --features gui-eframe --all-targets -- -D warnings
cargo check --locked -p scancad-calibration --features opencv-calib
cargo check --locked -p scancad-vision --features opencv-vision

cargo test --locked --release --workspace -- --test-threads=1 | tee "${EV_DIR}/test_workspace.txt"
cargo test --locked --release -p scancad-desktop --features gui-eframe -- --test-threads=1 | tee "${EV_DIR}/test_gui_eframe.txt"
cargo test --locked --release -p scancad-calibration --features opencv-calib -- --test-threads=1 | tee "${EV_DIR}/test_opencv_calib_gate.txt"
cargo test --locked --release -p scancad-vision --features opencv-vision -- --test-threads=1 | tee "${EV_DIR}/test_opencv_vision_gate.txt"

cargo build --locked --release -p scancad-cli
cargo build --locked --release -p scancad-desktop --features gui-eframe
ldd target/release/scancad | tee "${EV_DIR}/ldd_scancad.txt"
ldd target/release/scancad-desktop | tee "${EV_DIR}/ldd_desktop.txt"

CLI="target/release/scancad"
"$CLI" doctor | tee "${EV_DIR}/doctor.txt"
"$CLI" check-contrast | tee "${EV_DIR}/contrast.txt"

for d in aama astm generic; do
  "$CLI" demo-export "$d" "${EV_DIR}/ref_rect_${d}.dxf"
  "$CLI" audit-dxf "${EV_DIR}/ref_rect_${d}.dxf" --dialect "$d" --json > "${EV_DIR}/self_audit_${d}.json"
done
"$CLI" demo-svg "${EV_DIR}/ref_rect.svg"
"$CLI" demo-pdf a4 "${EV_DIR}/ref_rect_tiled_a4.pdf"
"$CLI" demo-csv "${EV_DIR}/ref_rect.csv"
"$CLI" demo-png "${EV_DIR}/ref_rect.png"
"$CLI" qc-report json "${EV_DIR}/qc_report.json"

if "${EZDXF_PY}" -c "import ezdxf" >/dev/null 2>&1; then
  for d in aama astm generic; do
    "${EZDXF_PY}" qa/dxf/verify_dxf.py \
      "${EV_DIR}/ref_rect_${d}.dxf" \
      --dialect "$d" \
      --expected-pieces 1 \
      --strict \
      --json "${EV_DIR}/ezdxf_audit_${d}.json"
  done
  echo "ezdxf=PASS" | tee -a "${EV_DIR}/QUALIFICATION_STATUS.txt"
else
  echo "ezdxf=NOT_RUN (install into .venv-qa: python3 -m venv .venv-qa && .venv-qa/bin/pip install ezdxf==1.4.5)" | tee -a "${EV_DIR}/QUALIFICATION_STATUS.txt"
fi

bash packaging/linux/build_portable_tarball.sh "${VERSION}"
rm -rf "dist/scanCAD-${VERSION}-linux-x86_64-portable"
bash packaging/linux/build_deb.sh "${VERSION}"
bash scripts/export_source_bundle.sh "${VERSION}"

! tar -tzf "dist/scanCAD-${VERSION}-linux-x86_64-portable.tar.gz" | grep -E 'package\.json|preview_status'
! dpkg-deb -c "dist/scancad_${VERSION}_amd64.deb" | grep -E 'package\.json|preview_status'

(cd dist && sha256sum "scanCAD-${VERSION}-linux-x86_64-portable.tar.gz" "scancad_${VERSION}_amd64.deb" "scanCAD-${VERSION}-source.tar.gz" > SHA256SUMS.txt && sha256sum -c SHA256SUMS.txt)

if [[ "${SCANCAD_RUN_DEB_SMOKE:-0}" == "1" ]]; then
  sudo dpkg -i "dist/scancad_${VERSION}_amd64.deb"
  /usr/local/bin/scancad version
  /usr/local/bin/scancad doctor
  if command -v xvfb-run >/dev/null; then
    set +e
    xvfb-run -a -s "-screen 0 1280x800x24" timeout 5 /usr/local/bin/scancad-desktop > "${EV_DIR}/desktop_xvfb.log" 2>&1
    echo "xvfb_launch_exit=$?" | tee -a "${EV_DIR}/QUALIFICATION_STATUS.txt"
    set -e
  else
    echo "xvfb_launch=NOT_RUN (xvfb-run missing)" | tee -a "${EV_DIR}/QUALIFICATION_STATUS.txt"
  fi
  sudo dpkg --remove scancad
else
  echo "deb_install_smoke=NOT_RUN (set SCANCAD_RUN_DEB_SMOKE=1 on local Ubuntu runner)" | tee -a "${EV_DIR}/QUALIFICATION_STATUS.txt"
fi

if command -v pkg-config >/dev/null && pkg-config --exists opencv4; then
  echo "opencv4_system=$(pkg-config --modversion opencv4)" | tee -a "${EV_DIR}/QUALIFICATION_STATUS.txt"
else
  echo "opencv4_system=NOT_FOUND (native OpenCV bindings remain unpinned/NOT_RUN)" | tee -a "${EV_DIR}/QUALIFICATION_STATUS.txt"
fi

echo "PASS: Ubuntu local qualification finished. Evidence in ${EV_DIR}/ and dist/SHA256SUMS.txt"
