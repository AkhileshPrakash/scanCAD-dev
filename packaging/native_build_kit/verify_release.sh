#!/usr/bin/env bash
set -euo pipefail
cd "${1:-dist}"
sha256sum -c SHA256SUMS.txt
echo "ALL SHA-256 CHECKSUMS VERIFIED"
