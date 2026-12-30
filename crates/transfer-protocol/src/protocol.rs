//! Versioned wire models, QR pairing URI codec, request signing, replay protection,
//! and safe filename sanitization for scanCAD local-LAN transfers.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use scancad_capture::sha256_hex;
use scancad_project_store::{parse_json, JsonVal};

use crate::crypto::{constant_time_eq, hmac_sha256_hex};

pub const PROTOCOL_VERSION: &str = "scancad-transfer/v1";
pub const MAX_IMAGE_TRANSFER_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_PACKAGE_TRANSFER_BYTES: usize = 256 * 1024 * 1024;
pub const MAX_REQUEST_BODY_BYTES: usize = MAX_PACKAGE_TRANSFER_BYTES;
pub const MAX_TIMESTAMP_SKEW_SECS: u64 = 300;
pub const MAX_PAIRING_URI_LEN: usize = 2048;
const MAX_NONCE_CACHE_LEN: usize = 4096;
const MAX_NONCES_PER_DEVICE: usize = 512;

/// Escapes a string for JSON embedding.
pub(crate) fn json_esc(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        let safe = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if safe {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub(crate) fn percent_decode(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hi = hex_nibble(bytes[i + 1])
                    .ok_or_else(|| "Invalid percent-encoding hex digit".to_string())?;
                let lo = hex_nibble(bytes[i + 2])
                    .ok_or_else(|| "Invalid percent-encoding hex digit".to_string())?;
                out.push((hi << 4) | lo);
                i += 3;
            }
            b'%' => return Err("Truncated percent-encoding sequence".to_string()),
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| "Invalid UTF-8 in URI component".to_string())
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn obj_str(map: &BTreeMap<String, JsonVal>, key: &str) -> Option<String> {
    match map.get(key) {
        Some(JsonVal::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

pub(crate) fn obj_u64(map: &BTreeMap<String, JsonVal>, key: &str) -> Option<u64> {
    match map.get(key) {
        Some(JsonVal::Number(n)) if n.is_finite() && *n >= 0.0 => Some(n.round() as u64),
        _ => None,
    }
}

pub(crate) fn obj_bool(map: &BTreeMap<String, JsonVal>, key: &str) -> Option<bool> {
    match map.get(key) {
        Some(JsonVal::Bool(b)) => Some(*b),
        _ => None,
    }
}

/// Pairing offer advertised by the desktop receiver (manual entry or QR payload).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingOffer {
    pub protocol_version: String,
    pub desktop_id: String,
    pub desktop_name: String,
    pub host: String,
    pub port: u16,
    pub pairing_code: String,
    pub tls_fingerprint_sha256: String,
    pub expires_at_unix: u64,
}

impl PairingOffer {
    /// Encodes a scannable `scancad-pair://v1?...` URI for QR rendering on desktop.
    pub fn to_qr_uri(&self) -> String {
        format!(
            "scancad-pair://v1?v={}&id={}&name={}&host={}&port={}&code={}&fp={}&exp={}",
            percent_encode(&self.protocol_version),
            percent_encode(&self.desktop_id),
            percent_encode(&self.desktop_name),
            percent_encode(&self.host),
            self.port,
            percent_encode(&self.pairing_code),
            percent_encode(&self.tls_fingerprint_sha256),
            self.expires_at_unix,
        )
    }

    /// Parses and validates a `scancad-pair://v1?...` URI.
    pub fn from_qr_uri(uri: &str) -> Result<Self, String> {
        let trimmed = uri.trim();
        if trimmed.len() > MAX_PAIRING_URI_LEN {
            return Err("Pairing URI exceeds maximum allowed length (2048 bytes)".to_string());
        }
        let rest = trimmed
            .strip_prefix("scancad-pair://v1?")
            .ok_or_else(|| "Unsupported pairing URI scheme (expected scancad-pair://v1?)".to_string())?;
        let mut params = BTreeMap::new();
        for pair in rest.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair
                .split_once('=')
                .ok_or_else(|| "Malformed pairing URI parameter".to_string())?;
            let dk = percent_decode(k)?;
            let dv = percent_decode(v)?;
            if params.insert(dk, dv).is_some() {
                return Err("Duplicate parameter in pairing URI".to_string());
            }
        }
        let version = params
            .get("v")
            .cloned()
            .unwrap_or_else(|| PROTOCOL_VERSION.to_string());
        if version != PROTOCOL_VERSION {
            return Err(format!("Incompatible pairing protocol version '{version}'"));
        }
        let port: u16 = params
            .get("port")
            .ok_or_else(|| "Missing port in pairing URI".to_string())?
            .parse()
            .map_err(|_| "Invalid port in pairing URI".to_string())?;
        if port == 0 {
            return Err("Pairing URI port must be nonzero".to_string());
        }
        let host = params
            .get("host")
            .cloned()
            .filter(|s| {
                !s.trim().is_empty()
                    && s.len() <= 253
                    && !s.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '/' | '\\' | '@' | '?' | '#'))
            })
            .ok_or_else(|| "Missing or unsafe host in pairing URI".to_string())?;
        let code = params
            .get("code")
            .cloned()
            .filter(|s| s.len() == 6 && s.chars().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| "Pairing code must be exactly 6 ASCII digits".to_string())?;
        let exp: u64 = params
            .get("exp")
            .ok_or_else(|| "Missing expiry timestamp in pairing URI".to_string())?
            .parse()
            .map_err(|_| "Invalid expiry timestamp in pairing URI".to_string())?;

        Ok(Self {
            protocol_version: version,
            desktop_id: params
                .get("id")
                .cloned()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Missing desktop_id in pairing URI".to_string())?,
            desktop_name: params
                .get("name")
                .cloned()
                .unwrap_or_else(|| "scanCAD Desktop".to_string()),
            host,
            port,
            pairing_code: code,
            tls_fingerprint_sha256: params.get("fp").cloned().unwrap_or_default(),
            expires_at_unix: exp,
        })
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"protocol_version\":\"{}\",\"desktop_id\":\"{}\",\"desktop_name\":\"{}\",\"host\":\"{}\",\"port\":{},\"pairing_code\":\"{}\",\"tls_fingerprint_sha256\":\"{}\",\"expires_at_unix\":{}}}",
            json_esc(&self.protocol_version),
            json_esc(&self.desktop_id),
            json_esc(&self.desktop_name),
            json_esc(&self.host),
            self.port,
            json_esc(&self.pairing_code),
            json_esc(&self.tls_fingerprint_sha256),
            self.expires_at_unix,
        )
    }
}

/// Request sent by an Android phone to initiate pairing (never auto-approved).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingRequest {
    pub protocol_version: String,
    pub device_id: String,
    pub device_name: String,
    pub model: String,
    pub pairing_code: String,
    pub requested_at_unix: u64,
}

impl PairingRequest {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"protocol_version\":\"{}\",\"device_id\":\"{}\",\"device_name\":\"{}\",\"model\":\"{}\",\"pairing_code\":\"{}\",\"requested_at_unix\":{}}}",
            json_esc(&self.protocol_version),
            json_esc(&self.device_id),
            json_esc(&self.device_name),
            json_esc(&self.model),
            json_esc(&self.pairing_code),
            self.requested_at_unix,
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let val = parse_json(raw)?;
        let JsonVal::Object(map) = val else {
            return Err("PairingRequest must be a JSON object".to_string());
        };
        let protocol_version = obj_str(&map, "protocol_version")
            .unwrap_or_else(|| PROTOCOL_VERSION.to_string());
        if protocol_version != PROTOCOL_VERSION {
            return Err(format!("Unsupported protocol version '{protocol_version}'"));
        }
        let device_id = obj_str(&map, "device_id")
            .filter(|s| !s.trim().is_empty() && s.len() <= 128)
            .ok_or_else(|| "Missing or invalid device_id".to_string())?;
        let device_name = obj_str(&map, "device_name")
            .filter(|s| !s.trim().is_empty() && s.len() <= 128)
            .ok_or_else(|| "Missing or invalid device_name".to_string())?;
        let pairing_code = obj_str(&map, "pairing_code")
            .filter(|s| s.len() == 6 && s.chars().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| "pairing_code must be 6 digits".to_string())?;
        Ok(Self {
            protocol_version,
            device_id,
            device_name,
            model: obj_str(&map, "model").unwrap_or_default(),
            pairing_code,
            requested_at_unix: obj_u64(&map, "requested_at_unix").unwrap_or(0),
        })
    }
}

/// Desktop response to a pairing request (explicitly approved or denied by the operator).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingDecision {
    pub approved: bool,
    pub device_id: String,
    pub shared_secret_hex: Option<String>,
    pub desktop_id: String,
    pub desktop_name: String,
    pub tls_fingerprint_sha256: String,
    pub reason: String,
}

impl PairingDecision {
    pub fn to_json(&self) -> String {
        let secret_json = match &self.shared_secret_hex {
            Some(s) => format!("\"{}\"", json_esc(s)),
            None => "null".to_string(),
        };
        format!(
            "{{\"approved\":{},\"device_id\":\"{}\",\"shared_secret_hex\":{secret_json},\"desktop_id\":\"{}\",\"desktop_name\":\"{}\",\"tls_fingerprint_sha256\":\"{}\",\"reason\":\"{}\"}}",
            self.approved,
            json_esc(&self.device_id),
            json_esc(&self.desktop_id),
            json_esc(&self.desktop_name),
            json_esc(&self.tls_fingerprint_sha256),
            json_esc(&self.reason),
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let val = parse_json(raw)?;
        let JsonVal::Object(map) = val else {
            return Err("PairingDecision must be a JSON object".to_string());
        };
        Ok(Self {
            approved: obj_bool(&map, "approved").unwrap_or(false),
            device_id: obj_str(&map, "device_id").unwrap_or_default(),
            shared_secret_hex: obj_str(&map, "shared_secret_hex"),
            desktop_id: obj_str(&map, "desktop_id").unwrap_or_default(),
            desktop_name: obj_str(&map, "desktop_name").unwrap_or_default(),
            tls_fingerprint_sha256: obj_str(&map, "tls_fingerprint_sha256").unwrap_or_default(),
            reason: obj_str(&map, "reason").unwrap_or_default(),
        })
    }
}

/// Trusted paired mobile device stored on the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedDevice {
    pub device_id: String,
    pub device_name: String,
    pub model: String,
    pub shared_secret_hex: String,
    pub paired_at_unix: u64,
    pub last_seen_unix: u64,
    pub revoked: bool,
}

/// Metadata accompanying an uploaded image file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTransferMeta {
    pub project_id: String,
    pub piece_name: String,
    pub piece_kind: String,
    pub filename: String,
    pub mime_type: String,
    pub sha256: String,
    pub calibration_status: String,
    pub capture_timestamp_unix: u64,
    pub exif_orientation: u8,
    pub notes: String,
}

impl ImageTransferMeta {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"project_id\":\"{}\",\"piece_name\":\"{}\",\"piece_kind\":\"{}\",\"filename\":\"{}\",\"mime_type\":\"{}\",\"sha256\":\"{}\",\"calibration_status\":\"{}\",\"capture_timestamp_unix\":{},\"exif_orientation\":{},\"notes\":\"{}\"}}",
            json_esc(&self.project_id),
            json_esc(&self.piece_name),
            json_esc(&self.piece_kind),
            json_esc(&self.filename),
            json_esc(&self.mime_type),
            json_esc(&self.sha256),
            json_esc(&self.calibration_status),
            self.capture_timestamp_unix,
            self.exif_orientation,
            json_esc(&self.notes),
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let val = parse_json(raw)?;
        let JsonVal::Object(map) = val else {
            return Err("ImageTransferMeta must be a JSON object".to_string());
        };
        let filename = sanitize_filename(
            &obj_str(&map, "filename").ok_or_else(|| "Missing filename".to_string())?,
        )?;
        let sha256 = obj_str(&map, "sha256")
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
            .ok_or_else(|| "sha256 must be 64 hex characters".to_string())?
            .to_lowercase();
        Ok(Self {
            project_id: obj_str(&map, "project_id").unwrap_or_else(|| "inbox".to_string()),
            piece_name: obj_str(&map, "piece_name").unwrap_or_else(|| "Untitled".to_string()),
            piece_kind: obj_str(&map, "piece_kind").unwrap_or_else(|| "Other".to_string()),
            filename,
            mime_type: obj_str(&map, "mime_type").unwrap_or_else(|| "application/octet-stream".to_string()),
            sha256,
            calibration_status: obj_str(&map, "calibration_status")
                .unwrap_or_else(|| "UNCALIBRATED".to_string()),
            capture_timestamp_unix: obj_u64(&map, "capture_timestamp_unix").unwrap_or(0),
            exif_orientation: obj_u64(&map, "exif_orientation").unwrap_or(1).clamp(1, 8) as u8,
            notes: obj_str(&map, "notes").unwrap_or_default(),
        })
    }
}

/// Headers authenticating every post-pairing transfer request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthHeaders {
    pub protocol_version: String,
    pub device_id: String,
    pub timestamp_unix: u64,
    pub nonce: String,
    pub body_sha256: String,
    pub signature_hex: String,
}

/// Canonical signing input for HMAC-SHA256 request verification.
pub struct SignedRequestInput<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub timestamp_unix: u64,
    pub nonce: &'a str,
    pub body: &'a [u8],
}

fn canonical_string(method: &str, path: &str, timestamp_unix: u64, nonce: &str, body_sha256: &str) -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        PROTOCOL_VERSION,
        method.to_ascii_uppercase(),
        path,
        timestamp_unix,
        nonce,
        body_sha256,
    )
}

/// Builds signed authentication headers using the shared device secret.
pub fn build_signed_headers(
    device_id: &str,
    shared_secret_hex: &str,
    req: &SignedRequestInput<'_>,
) -> AuthHeaders {
    let body_sha256 = sha256_hex(req.body);
    let canon = canonical_string(req.method, req.path, req.timestamp_unix, req.nonce, &body_sha256);
    let signature_hex = hmac_sha256_hex(shared_secret_hex.as_bytes(), canon.as_bytes());
    AuthHeaders {
        protocol_version: PROTOCOL_VERSION.to_string(),
        device_id: device_id.to_string(),
        timestamp_unix: req.timestamp_unix,
        nonce: req.nonce.to_string(),
        body_sha256,
        signature_hex,
    }
}

/// Bounded per-device nonce replay cache preventing captured requests from being replayed
/// and preventing one device from evicting another device's active nonces.
#[derive(Debug, Default)]
pub struct NonceCache {
    by_device: BTreeMap<String, VecDeque<(String, u64)>>,
    total_len: usize,
}

impl NonceCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if `(device_id, nonce)` is fresh and inserts it; `false` on replay.
    pub fn check_and_insert(&mut self, device_id: &str, nonce: &str, now_unix: u64) -> bool {
        let cutoff = now_unix.saturating_sub(MAX_TIMESTAMP_SKEW_SECS * 2);
        let mut pruned = 0usize;
        for q in self.by_device.values_mut() {
            while let Some((_, ts)) = q.front() {
                if *ts < cutoff {
                    q.pop_front();
                    pruned += 1;
                } else {
                    break;
                }
            }
        }
        self.total_len = self.total_len.saturating_sub(pruned);
        self.by_device.retain(|_, q| !q.is_empty());

        let q = self.by_device.entry(device_id.to_string()).or_default();
        if q.iter().any(|(n, _)| n == nonce) {
            return false;
        }
        if q.len() >= MAX_NONCES_PER_DEVICE {
            q.pop_front();
            self.total_len = self.total_len.saturating_sub(1);
        }
        if self.total_len >= MAX_NONCE_CACHE_LEN {
            // Evict only the oldest entry from the largest device bucket.
            if let Some((_, largest)) = self.by_device.iter_mut().max_by_key(|(_, b)| b.len()) {
                if largest.pop_front().is_some() {
                    self.total_len = self.total_len.saturating_sub(1);
                }
            }
        }
        self.by_device
            .entry(device_id.to_string())
            .or_default()
            .push_back((nonce.to_string(), now_unix));
        self.total_len += 1;
        true
    }
}

/// Verifies protocol version, timestamp freshness, body SHA-256, HMAC-SHA256 signature, and nonce replay.
pub fn verify_signed_request(
    headers: &AuthHeaders,
    shared_secret_hex: &str,
    method: &str,
    path: &str,
    body: &[u8],
    now_unix: u64,
    nonce_cache: &mut NonceCache,
) -> Result<(), String> {
    if headers.protocol_version != PROTOCOL_VERSION {
        return Err(format!("Unsupported protocol version '{}'", headers.protocol_version));
    }
    if headers.nonce.len() < 8 || headers.nonce.len() > 128 {
        return Err("Request nonce length must be between 8 and 128 bytes".to_string());
    }
    let skew = now_unix.abs_diff(headers.timestamp_unix);
    if skew > MAX_TIMESTAMP_SKEW_SECS {
        return Err(format!(
            "Request timestamp outside allowed window (skew {skew}s > {MAX_TIMESTAMP_SKEW_SECS}s)"
        ));
    }
    let actual_body_hash = sha256_hex(body);
    if !constant_time_eq(
        actual_body_hash.as_bytes(),
        headers.body_sha256.to_ascii_lowercase().as_bytes(),
    ) {
        return Err("Body SHA-256 mismatch".to_string());
    }
    let canon = canonical_string(method, path, headers.timestamp_unix, &headers.nonce, &actual_body_hash);
    let expected_sig = hmac_sha256_hex(shared_secret_hex.as_bytes(), canon.as_bytes());
    if !constant_time_eq(
        expected_sig.as_bytes(),
        headers.signature_hex.to_ascii_lowercase().as_bytes(),
    ) {
        return Err("Invalid request HMAC-SHA256 signature".to_string());
    }
    if !nonce_cache.check_and_insert(&headers.device_id, &headers.nonce, now_unix) {
        return Err("Replayed request nonce rejected".to_string());
    }
    Ok(())
}

/// Sanitizes an incoming filename to prevent traversal, absolute paths, separators, and control chars.
pub fn sanitize_filename(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Filename must not be empty".to_string());
    }
    if trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains('\0')
    {
        return Err(format!("Unsafe filename rejected: '{raw}'"));
    }
    let mut cleaned = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ' ') {
            cleaned.push(ch);
        } else {
            cleaned.push('_');
        }
    }
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        return Err("Filename sanitized to empty string".to_string());
    }
    if cleaned.len() > 140 {
        return Err("Filename exceeds 140 characters".to_string());
    }
    Ok(cleaned)
}

/// Returns a safe non-colliding path inside `dir` by appending `_2`, `_3`, ... if needed.
pub fn unique_non_colliding_path(dir: &Path, safe_filename: &str) -> PathBuf {
    let candidate = dir.join(safe_filename);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(safe_filename);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("capture");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("");
    for idx in 2..10_000 {
        let next_name = if ext.is_empty() {
            format!("{stem}_{idx}")
        } else {
            format!("{stem}_{idx}.{ext}")
        };
        let next_path = dir.join(next_name);
        if !next_path.exists() {
            return next_path;
        }
    }
    dir.join(format!("{stem}_overflow"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_offer_qr_uri_round_trips() {
        let offer = PairingOffer {
            protocol_version: PROTOCOL_VERSION.to_string(),
            desktop_id: "desk-01".to_string(),
            desktop_name: "Studio PC #1".to_string(),
            host: "192.168.1.42".to_string(),
            port: 47812,
            pairing_code: "482917".to_string(),
            tls_fingerprint_sha256: "a".repeat(64),
            expires_at_unix: 1_900_000_000,
        };
        let uri = offer.to_qr_uri();
        assert!(uri.starts_with("scancad-pair://v1?"));
        let parsed = PairingOffer::from_qr_uri(&uri).expect("parse uri");
        assert_eq!(parsed, offer);
    }

    #[test]
    fn sanitize_filename_rejects_traversal_and_separators() {
        assert!(sanitize_filename("../evil.jpg").is_err());
        assert!(sanitize_filename("sub/file.jpg").is_err());
        assert!(sanitize_filename("sub\\file.jpg").is_err());
        assert!(sanitize_filename("C:\\evil.jpg").is_err());
        assert!(sanitize_filename("..").is_err());
        assert_eq!(sanitize_filename("front_bodice 01.jpg").unwrap(), "front_bodice 01.jpg");
    }

    #[test]
    fn verify_signed_request_rejects_tamper_skew_and_replay() {
        let secret = "deadbeef".repeat(8);
        let body = b"pattern-bytes";
        let now = 1_700_000_000u64;
        let headers = build_signed_headers(
            "m20-01",
            &secret,
            &SignedRequestInput {
                method: "POST",
                path: "/v1/transfer/image",
                timestamp_unix: now,
                nonce: "nonce-123456",
                body,
            },
        );
        let mut cache = NonceCache::new();
        assert!(verify_signed_request(
            &headers,
            &secret,
            "POST",
            "/v1/transfer/image",
            body,
            now + 5,
            &mut cache
        )
        .is_ok());

        // Replay must fail.
        assert!(verify_signed_request(
            &headers,
            &secret,
            "POST",
            "/v1/transfer/image",
            body,
            now + 6,
            &mut cache
        )
        .unwrap_err()
        .contains("Replayed"));

        // Tampered body must fail.
        let mut cache2 = NonceCache::new();
        assert!(verify_signed_request(
            &headers,
            &secret,
            "POST",
            "/v1/transfer/image",
            b"tampered-bytes",
            now,
            &mut cache2
        )
        .is_err());

        // Stale timestamp must fail.
        assert!(verify_signed_request(
            &headers,
            &secret,
            "POST",
            "/v1/transfer/image",
            body,
            now + MAX_TIMESTAMP_SKEW_SECS + 10,
            &mut cache2
        )
        .unwrap_err()
        .contains("window"));
    }
}
