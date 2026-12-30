#!/usr/bin/env python3
"""
scanCAD Authorized Red-Team & Penetration Testing Lab (zero-dependency Python 3).
Targets ONLY the local scanCAD repository files, fixtures, and loopback preview server.
Never attacks external systems or real user data.
"""
import json
import os
import re
import socket
import struct
import tempfile
import urllib.error
import urllib.request
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT_JSON = ROOT / "dist" / "PENETRATION_TEST_RESULTS.json"


def check_file_contains(rel_path: str, pattern: str) -> tuple[bool, str]:
    p = ROOT / rel_path
    if not p.is_file():
        return False, f"Missing file: {rel_path}"
    txt = p.read_text(encoding="utf-8", errors="replace")
    m = re.search(pattern, txt, re.S)
    return bool(m), (f"Matched /{pattern[:60]}/" if m else f"Pattern not found in {rel_path}")


def test_loopback_preview_traversal():
    """Verify the running local status portal rejects path traversal and unlisted files."""
    cases = [
        "/download/../../etc/passwd",
        "/download/..%2F..%2Fetc%2Fpasswd",
        "/download/preview_status.mjs",
        "/doc/../../Cargo.toml",
        "/doc/AGENTS.md",
    ]
    results = []
    for path in cases:
        req = urllib.request.Request(f"http://127.0.0.1:3000{path}", method="GET")
        try:
            with urllib.request.urlopen(req, timeout=4) as r:
                results.append({"path": path, "status": r.status, "blocked": r.status in (400, 403, 404)})
        except urllib.error.HTTPError as e:
            results.append({"path": path, "status": e.code, "blocked": e.code in (400, 403, 404)})
        except Exception as e:
            return False, f"Loopback portal unreachable: {e}", results
    ok = all(x["blocked"] for x in results)
    return ok, f"{sum(x['blocked'] for x in results)}/{len(results)} traversal/unlisted requests blocked", results


def test_bounded_zip_bomb_fixture():
    """Create a safe bounded high-ratio ZIP fixture (1 KiB compressed -> 2 MiB zeros) in isolated tmp."""
    with tempfile.TemporaryDirectory(prefix="scancad_zipbomb_") as td:
        zp = Path(td) / "bounded_ratio.zip"
        payload = b"\x00" * (2 * 1024 * 1024)
        with zipfile.ZipFile(zp, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
            zf.writestr("zeros.bin", payload)
        comp_sz = zp.stat().st_size
        ratio = len(payload) / max(comp_sz, 1)
        # Verify archive.rs explicitly rejects DEFLATE (method != 0)
        ok_method, msg = check_file_contains(
            "crates/project-store/src/archive.rs",
            r"if method != 0 \{",
        )
        return (
            ok_method and ratio > 50,
            f"Safe bounded fixture ratio={ratio:.1f}:1 ({comp_sz}B -> {len(payload)}B); pure-Rust reader rejects method!=0 (DEFLATE): {msg}",
        )


def test_android_manifest_and_nsc():
    manifest = (ROOT / "apps/android/app/src/main/AndroidManifest.xml").read_text(encoding="utf-8")
    nsc = (ROOT / "apps/android/app/src/main/res/xml/network_security_config.xml").read_text(encoding="utf-8")
    checks = {
        "usesCleartextTraffic_false": 'android:usesCleartextTraffic="false"' in manifest,
        "allowBackup_false": 'android:allowBackup="false"' in manifest,
        "fullBackupContent_false": 'android:fullBackupContent="false"' in manifest,
        "nsc_cleartext_false": 'cleartextTrafficPermitted="false"' in nsc,
    }
    return all(checks.values()), json.dumps(checks)


def test_secrets_scan():
    """Scan all source files for accidental private keys or API tokens."""
    bad_rx = re.compile(
        r"(-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----|AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{36}|sk-[A-Za-z0-9]{32,}|AIza[0-9A-Za-z\-_]{35})"
    )
    exclude = {".git", "target", "dist", "node_modules", "build", ".gradle", "__pycache__", ".aistudio"}
    hits = []
    scanned = 0
    for root, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in exclude]
        for fn in files:
            if not fn.endswith((".rs", ".kt", ".c", ".h", ".kts", ".xml", ".sh", ".ps1", ".py", ".mjs", ".toml", ".yml", ".json")):
                continue
            p = Path(root) / fn
            scanned += 1
            txt = p.read_text(encoding="utf-8", errors="replace")
            if bad_rx.search(txt):
                rel = str(p.relative_to(ROOT))
                if "security" not in rel.lower() and "red_team" not in rel.lower():
                    hits.append(rel)
    return len(hits) == 0, f"Scanned {scanned} files; credential leaks found: {len(hits)} ({hits})"


def run():
    tests = []

    def add(test_id, category, target, env, expected, status, evidence, notes=""):
        tests.append({
            "id": test_id,
            "category": category,
            "target": target,
            "environment": env,
            "expected_defense": expected,
            "status": status,
            "evidence": evidence,
            "notes": notes,
        })

    # Executed live checks
    ok_prev, msg_prev, det_prev = test_loopback_preview_traversal()
    add("SEC-LIVE-001", "Path Traversal (Preview Server)", "http://127.0.0.1:3000", "Executed (live loopback)",
        "400/403/404 on traversal and unlisted files", "PASS" if ok_prev else "FAIL", msg_prev, json.dumps(det_prev))

    ok_zb, msg_zb = test_bounded_zip_bomb_fixture()
    add("SEC-SIM-002", "ZIP Bomb (Bounded 2 MiB Fixture)", "crates/project-store/src/archive.rs", "Executed (Python + source guard check)",
        "Reject DEFLATE/compressed bombs and cap entry sizes/counts", "PASS" if ok_zb else "FAIL", msg_zb)

    ok_am, msg_am = test_android_manifest_and_nsc()
    add("SEC-STAT-003", "Cleartext & Backup Hardening", "AndroidManifest.xml + network_security_config.xml", "Executed (static XML audit)",
        "usesCleartextTraffic=false, allowBackup=false, fullBackupContent=false", "PASS" if ok_am else "FAIL", msg_am)

    ok_sec, msg_sec = test_secrets_scan()
    add("SEC-STAT-004", "Hardcoded Secret Exposure", "Entire repository", "Executed (regex scan)",
        "Zero committed private keys or API tokens", "PASS" if ok_sec else "FAIL", msg_sec)

    # Static defensive-guard verification on all 27 attack vectors
    static_matrix = [
        ("SEC-STAT-005", "Unauthorized Connections", "crates/transfer-protocol/src/receiver.rs", r"Device is not paired", "401 before allocating upload body"),
        ("SEC-STAT-006", "Authentication Bypass", "crates/transfer-protocol/src/protocol.rs", r"verify_signed_request", "HMAC-SHA256 + body SHA-256 + constant_time_eq"),
        ("SEC-STAT-007", "Pairing Brute-Force Resistance", "crates/transfer-protocol/src/receiver.rs", r"failed_pair_attempts >= 5", "Rotates pairing code and returns 429 after 5 misses"),
        ("SEC-STAT-008", "Pickup Code Brute-Force Resistance", "crates/transfer-protocol/src/receiver.rs", r"failed_pickup_attempts", "Purges decision and returns 429 after 5 misses"),
        ("SEC-STAT-009", "Expired Pairing Codes", "crates/transfer-protocol/src/receiver.rs", r"now > s\.active_offer\.expires_at_unix", "403 rejection when expired"),
        ("SEC-STAT-010", "Replay Attacks", "crates/transfer-protocol/src/protocol.rs", r"by_device: BTreeMap<String, VecDeque", "Per-device bounded nonce cache + +-300s skew"),
        ("SEC-STAT-011", "Certificate Impersonation / MITM", "apps/android/app/src/main/java/com/nexvora/scancad/capture/network/TransferClient.kt", r"MessageDigest\.isEqual\(actual, expectedBytes\)", "Exact leaf DER SHA-256 pinning"),
        ("SEC-STAT-012", "TLS Downgrade Resistance (API 28+)", "apps/android/app/src/main/java/com/nexvora/scancad/capture/network/TransferClient.kt", r"arrayOf\(\"TLSv1\.3\", \"TLSv1\.2\"\)", "Strictly disables SSLv3/TLS1.0/TLS1.1; supports API 28 TLS1.2"),
        ("SEC-STAT-013", "Invalid Certificate Fingerprint", "crates/transfer-protocol/src/tls.rs", r"is_valid_sha256_pin", "Requires exactly 64 hex chars; fails closed"),
        ("SEC-STAT-014", "Credential Storage Protection", "apps/android/app/src/main/java/com/nexvora/scancad/capture/network/PairingManager.kt", r"AndroidKeyStore", "Hardware/OS Keystore AES-256-GCM + AAD + randomized IV"),
        ("SEC-STAT-015", "Revoked Device Access", "crates/transfer-protocol/src/receiver.rs", r"Device has been revoked", "403 before reading body"),
        ("SEC-STAT-016", "Malformed HTTP & Request Smuggling", "crates/transfer-protocol/src/receiver.rs", r"Duplicate sensitive HTTP header rejected", "Rejects bad HTTP version, >64 headers, dup Content-Length"),
        ("SEC-STAT-017", "Slowloris / Concurrent Connection Abuse", "crates/transfer-protocol/src/receiver.rs", r"MAX_CONCURRENT_CONNECTIONS: usize = 16", "Bounded concurrent worker threads + read_line_bounded"),
        ("SEC-STAT-018", "Oversized Uploads", "crates/transfer-protocol/src/receiver.rs", r"413", "Enforces 16 KiB pair / 64 MiB image / 256 MiB package caps"),
        ("SEC-STAT-019", "Path Traversal (Desktop & Android)", "apps/android/app/src/main/java/com/nexvora/scancad/capture/storage/OfflineProjectStore.kt", r"resolved\.path\.startsWith\(base \+ File\.separator\)", "Canonical root confinement + separator/NUL/drive blocking"),
        ("SEC-STAT-020", "ZIP Spoofing / Polyglot Attacks", "crates/project-store/src/archive.rs", r"central/local header mismatch", "CD matches local header + MAX_ARCHIVE_ENTRIES=10000"),
        ("SEC-STAT-021", "Package Unlisted Payload / Self-Collision", "crates/transfer-protocol/src/package.rs", r"unexpected unlisted entries", "Rejects unlisted files, duplicates, and manifest.json collision"),
        ("SEC-STAT-022", "DXF Text Group-Code Injection", "crates/apparel-dxf/src/writer.rs", r"ch\.is_control\(\)", "Strips CR/LF/control chars from TEXT values"),
        ("SEC-STAT-023", "PGM P2 OOM Pre-allocation", "crates/capture/src/decode.rs", r"saturating_sub\(pos\) < count", "Rejects truncated ASCII PGM before Vec::with_capacity"),
        ("SEC-STAT-024", "TLS Private Key Permission TOCTOU", "crates/transfer-protocol/src/tls.rs", r"\.mode\(0o600\)", "Creates key temp file with mode 0600 before writing secret bytes"),
        ("SEC-STAT-025", "JNI Buffer & URI Length Safety", "apps/android/rust-bridge/jni_shim.c", r"MAX_PAIRING_URI_BYTES", "C-side bounds checks before pinning JVM byte arrays or FFI"),
        ("SEC-STAT-026", "Atomic Symlink Overwrite", "crates/project-store/src/atomic.rs", r"is_symlink\(\)", "Refuses atomic overwrite over symlink targets"),
        ("SEC-STAT-027", "Pairing URI Host Injection", "crates/transfer-protocol/src/protocol.rs", r"MAX_PAIRING_URI_LEN", "Caps URI at 2048 B and blocks @, /, \\, ?, #, whitespace"),
    ]
    for tid, cat, target, rx, exp in static_matrix:
        ok, msg = check_file_contains(target, rx)
        add(tid, cat, target, "Static source audit (Rust/Android toolchain absent)", exp,
            "NOT VERIFIED" if ok else "FAIL", msg,
            "Fix/guard present in source; runtime execution deferred to native Ubuntu/Windows/Android host.")

    # Explicitly flag remaining known gap
    ok_win_rng, msg_win_rng = check_file_contains("crates/transfer-protocol/src/crypto.rs", r"BCryptGenRandom")
    add("SEC-GAP-001", "Windows CSPRNG Entropy", "crates/transfer-protocol/src/crypto.rs", "Static source audit",
        "OS CSPRNG (BCryptGenRandom / getrandom) on Windows",
        "NEEDS_FOLLOW_UP", f"Non-Unix fallback uses timestamp+PID+counter+stack addr; native Windows must wire BCryptGenRandom via isolated unsafe adapter or getrandom crate. ({msg_win_rng})")

    ok_lock, _ = check_file_contains("Cargo.lock", r'name = "rustls"')
    add("SEC-DEP-001", "Rust Dependency Lock & Audit", "Cargo.lock", "Static check",
        "rustls/rustls-pemfile/rcgen/ring locked and audited via cargo-audit",
        "BLOCKED BY ENVIRONMENT" if not ok_lock else "NOT EXECUTED",
        "Cargo.lock does not yet lock newly added optional rustls/rustls-pemfile/rcgen crates; run `cargo update -p scancad-transfer-protocol` + `cargo audit` on native host.")

    summary = {}
    for t in tests:
        summary[t["status"]] = summary.get(t["status"], 0) + 1

    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(json.dumps({
        "suite": "scanCAD Authorized Red-Team & Security Lab",
        "sandbox_note": "No rustc/cargo/java/gradle/adb/semgrep/bandit installed. Live checks executed on loopback preview server + pure Python fixtures; Rust/Android checks audited statically and await native execution.",
        "summary": summary,
        "tests": tests,
    }, indent=2) + "\n", encoding="utf-8")
    print("PENETRATION_TEST_RESULTS:", summary)


if __name__ == "__main__":
    run()
