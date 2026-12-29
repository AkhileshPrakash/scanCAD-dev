#!/usr/bin/env bash
set -euo pipefail

# scanCAD by Nexvora — Deterministic reproducible source export bundler
# Excludes container preview shims (package.json, scripts/preview_status.mjs, metadata.json),
# build outputs, VCS metadata, node_modules, local DBs, and secret env files.

VERSION="${1:-0.1.0-alpha.0}"
OUT_DIR="${OUT_DIR:-dist}"
STAGE_NAME="scanCAD-${VERSION}-source"
TAR_PATH="${OUT_DIR}/${STAGE_NAME}.tar.gz"
MANIFEST_PATH="${OUT_DIR}/SOURCE_MANIFEST.sha256"
SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-0}"

mkdir -p "${OUT_DIR}"

FILE_LIST="$(mktemp)"
trap 'rm -f "${FILE_LIST}"' EXIT

LC_ALL=C find . -type f \
  ! -path './.git/*' \
  ! -path './target/*' \
  ! -path './dist/*' \
  ! -path './node_modules/*' \
  ! -path './.venv*' \
  ! -path './__pycache__/*' \
  ! -path '*/__pycache__/*' \
  ! -name 'package.json' \
  ! -name 'package-lock.json' \
  ! -name 'bun.lock' \
  ! -name 'bun.lockb' \
  ! -name 'preview_status.mjs' \
  ! -name 'metadata.json' \
  ! -name '.env' \
  ! -name '.env.*' \
  ! -name '*.db' \
  ! -name '*.pyc' \
  ! -name '*.log' \
  | sed 's|^\./||' \
  | LC_ALL=C sort > "${FILE_LIST}"

if [[ ! -s "${FILE_LIST}" ]]; then
  echo "error: empty source file list" >&2
  exit 1
fi

# Per-file SHA-256 manifest (sorted, reproducible)
xargs -d '\n' sha256sum < "${FILE_LIST}" > "${MANIFEST_PATH}"

# Deterministic gzipped tarball with normalized mtime, uid/gid, and path prefix
tar \
  --format=gnu \
  --sort=name \
  --mtime="@${SOURCE_DATE_EPOCH}" \
  --owner=0 \
  --group=0 \
  --numeric-owner \
  --transform="s|^|${STAGE_NAME}/|" \
  -cf - \
  -T "${FILE_LIST}" \
  | gzip -n > "${TAR_PATH}"

(cd "${OUT_DIR}" && sha256sum "$(basename "${TAR_PATH}")" > "$(basename "${TAR_PATH}").sha256")

COUNT="$(wc -l < "${FILE_LIST}")"
SIZE="$(wc -c < "${TAR_PATH}")"
HASH="$(awk '{print $1}' "${TAR_PATH}.sha256")"
echo "OK: Exported ${TAR_PATH} (${COUNT} files, ${SIZE} bytes, sha256=${HASH})"
echo "OK: Wrote per-file manifest at ${MANIFEST_PATH}"
