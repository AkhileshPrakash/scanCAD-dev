#!/usr/bin/env bash
set -euo pipefail

# Official release branding verification for scanCAD by Nexvora.
# Checks documentation, metadata, and source files for stale draft spelling ("Nexvor" not followed by "a")
# and verifies required attribution/policy files exist. Does not obstruct legitimate forks.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

errors=0

for req in LICENSE AUTHORS NOTICE TRADEMARKS.md BRANDING.md; do
  if [[ ! -f "$req" ]]; then
    echo "FAIL: missing required attribution/governance file: $req"
    errors=$((errors + 1))
  fi
done

if ! grep -q "scanCAD by Nexvora" BRANDING.md; then
  echo "FAIL: BRANDING.md does not contain 'scanCAD by Nexvora'"
  errors=$((errors + 1))
fi

# Check active source & top-level governance docs (excluding historical decision/bug/changelog notes)
if grep -rnIE --exclude=check_branding.sh --exclude=check_branding.ps1 'Nexvor([^a]|$)|nexvor([^a]|$)' \
    README.md BRANDING.md START_AI_STUDIO.md AGENTS.md Cargo.toml docs crates apps scripts qa packaging 2>/dev/null; then
  echo "FAIL: found stale 'Nexvor' reference (must be 'Nexvora')"
  errors=$((errors + 1))
fi

if [[ -f "assets/branding/logo.svg" || -f "assets/branding/logo.png" ]]; then
  echo "INFO: logo asset detected — confirm owner-supplied rights before release"
else
  echo "PASS: no fabricated logo asset present (text-only fallback active)"
fi

if [[ "$errors" -gt 0 ]]; then
  echo "Branding check FAILED ($errors issue(s))"
  exit 1
fi

echo "PASS: scanCAD by Nexvora branding check passed"
