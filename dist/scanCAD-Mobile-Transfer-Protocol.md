# scanCAD Mobile Transfer Protocol Specification (`scancad-transfer/v1`)

## 1. Design Principles
- **Offline-first**: Android captures work completely without desktop connectivity.
- **Opt-in & Fail-Closed LAN**: Desktop listener is disabled by default, defaults to `127.0.0.1:47812`, and **refuses non-loopback LAN binds** unless `tls_terminator_configured = true` and a valid 64-hex `tls_fingerprint_sha256` is configured (`require_tls_for_lan = true` by default).
- **Explicit pairing approval + one-time delivery**: Pairing requests require manual **Approve** / **Deny** on desktop. Decision pickup requires the pairing code in `X-ScanCAD-Pair-Code` (constant-time compare) and is consumed immediately upon pickup (`BUG-SEC-005`).
- **Rate limiting**: 5 consecutive failed pairing code guesses return `429 Too Many Requests` and auto-rotate the 6-digit pairing code and expiry (`BUG-SEC-008`).
- **Pre-allocation safety**: `Transfer-Encoding: chunked` is rejected with `501 Not Implemented`. Per-route `Content-Length` caps (`0` GET, `16 KiB` pair request, `64 MiB` image, `256 MiB` package) and device auth/revocation checks execute **before** reading large request bodies (`BUG-SEC-007`).
- **Zero silent overwrites**: Originals are stored with SHA-256 provenance and collision-safe suffixes (`_2`, `_3`, ...).

## 2. Pairing URI (`scancad-pair://v1`)
```
scancad-pair://v1?v=scancad-transfer/v1&id=<desktop_id>&name=<name>&host=<ip>&port=<port>&code=<6digits>&fp=<tls_sha256>&exp=<unix>
```
- `code`: 6 ASCII digits, time-limited (`pairing_ttl_secs = 300`).
- `fp`: 64-hex SHA-256 fingerprint of the desktop TLS leaf certificate (enforced by fail-closed `X509TrustManager` + `HostnameVerifier` on Android `TLSv1.3`).

## 3. Endpoints
| Method | Path | Auth | Body Limit | Purpose |
|---|---|---|---|---|
| `GET` | `/v1/status` | None | `0 B` | Protocol version, desktop ID/name, `requires_approval: true`, `tls_configured`. |
| `POST` | `/v1/pair/request` | Valid non-expired 6-digit code | `16 KiB` | Queues phone in pending approval list (`202 Accepted`). Locks out & rotates after 5 failed codes (`429`). |
| `GET` | `/v1/pair/status?device_id=...` | `X-ScanCAD-Pair-Code` (constant-time) | `0 B` | One-time pickup of approval/denial decision (`202` pending, `200` decision consumed immediately). |
| `POST` | `/v1/transfer/image` | HMAC-SHA256 headers (checked pre-buffer) | `64 MiB` | Uploads raw image + `X-ScanCAD-Meta` URL-encoded JSON. |
| `POST` | `/v1/transfer/package` | HMAC-SHA256 headers (checked pre-buffer) | `256 MiB` | Uploads verified `.scancadcap.zip` package. |

## 4. Request Signing Headers
Every authenticated request includes:
- `X-ScanCAD-Version`: `scancad-transfer/v1`
- `X-ScanCAD-Device`: Paired `device_id`
- `X-ScanCAD-Timestamp`: Unix seconds (must satisfy `|now - ts| <= 300`)
- `X-ScanCAD-Nonce`: Unique random string (`8..=128` chars, checked against 4096-entry FIFO cache)
- `X-ScanCAD-Body-Sha256`: Lowercase hex SHA-256 of raw request body
- `X-ScanCAD-Signature`: Lowercase hex RFC 2104 `HMAC-SHA256(shared_secret_hex_utf8, canonical)`

Canonical signing string (LF-separated):
```
scancad-transfer/v1
<METHOD>
<PATH>
<TIMESTAMP>
<NONCE>
<BODY_SHA256>
```

## 5. Offline Package Format (`.scancadcap.zip`)
- Standard **STORE** (uncompressed, method 0) ZIP archive readable on Windows, Ubuntu, macOS, and Android.
- Contains `manifest.json` listing `relative_path`, `piece_name`, `piece_kind`, `calibration_status`, `sha256`, `byte_len`, and `exif_orientation`.
- Receiver validates CRC-32, duplicate names, traversal segments, total size (`<= 256 MiB`), and SHA-256 of EVERY file before atomic extraction.

## 6. Transport Encryption Status
- Android client enforces `usesCleartextTraffic="false"` and fail-closed `TLSv1.3` leaf SHA-256 certificate pinning via `X509TrustManager` + `HostnameVerifier`.
- Desktop std-only reference listener refuses non-loopback LAN binds unless a TLS terminator + 64-hex certificate fingerprint are configured. Native `rustls`/OS TLS listener termination remains an open native-host integration item (`BUG-AND-004`).
