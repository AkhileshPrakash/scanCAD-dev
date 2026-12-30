//! Pure-Rust RFC 2104 HMAC-SHA256, constant-time comparison, and entropy helpers.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use scancad_capture::sha256_bytes;

static FALLBACK_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Current Unix epoch time in seconds.
pub fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Lowercase hexadecimal encoder.
pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

/// Constant-time equality check for authentication tags and secrets.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let ab = a.get(i).copied().unwrap_or(0);
        let bb = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(ab ^ bb);
    }
    diff == 0
}

/// RFC 2104 HMAC-SHA256 built directly on `scancad_capture::sha256_bytes`.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut k_pad = [0u8; BLOCK];
    if key.len() > BLOCK {
        let hashed = sha256_bytes(key);
        k_pad[..32].copy_from_slice(&hashed);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }

    let mut inner = Vec::with_capacity(BLOCK + message.len());
    for b in k_pad {
        inner.push(b ^ 0x36);
    }
    inner.extend_from_slice(message);
    let inner_hash = sha256_bytes(&inner);

    let mut outer = Vec::with_capacity(BLOCK + 32);
    for b in k_pad {
        outer.push(b ^ 0x5C);
    }
    outer.extend_from_slice(&inner_hash);
    sha256_bytes(&outer)
}

/// Returns lowercase hex-encoded HMAC-SHA256 digest.
pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    hex_encode(&hmac_sha256(key, message))
}

/// Fills `buf` from OS entropy (`/dev/urandom` on Unix). On non-Unix targets without
/// an external crate, mixes nanosecond clock, process ID, stack address entropy, and a
/// monotonic counter through SHA-256 — native Windows builds SHOULD swap in BCryptGenRandom.
pub fn fill_entropy(buf: &mut [u8]) {
    #[cfg(unix)]
    {
        use std::fs::File;
        use std::io::Read;
        if let Ok(mut f) = File::open("/dev/urandom") {
            if f.read_exact(buf).is_ok() {
                return;
            }
        }
    }
    let mut written = 0usize;
    while written < buf.len() {
        let seq = FALLBACK_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id();
        let addr = buf.as_ptr() as usize;
        let mut seed = Vec::with_capacity(48);
        seed.extend_from_slice(&nanos.to_le_bytes());
        seed.extend_from_slice(&seq.to_le_bytes());
        seed.extend_from_slice(&pid.to_le_bytes());
        seed.extend_from_slice(&addr.to_le_bytes());
        let block = sha256_bytes(&seed);
        let take = (buf.len() - written).min(block.len());
        buf[written..written + take].copy_from_slice(&block[..take]);
        written += take;
    }
}

/// Generates a random lowercase hex token of `byte_len * 2` characters.
pub fn generate_token_hex(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len.max(16)];
    fill_entropy(&mut buf);
    hex_encode(&buf)
}

/// Generates a 6-digit manual pairing verification code (e.g. `"482917"`) without modulo bias.
pub fn generate_pairing_code() -> String {
    const LIMIT: u32 = 4_294_000_000;
    loop {
        let mut raw = [0u8; 4];
        fill_entropy(&mut raw);
        let val = u32::from_le_bytes(raw);
        if val < LIMIT {
            return format!("{:06}", val % 1_000_000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sha256_matches_rfc_4231_test_case_2() {
        // RFC 4231 Section 4.3: key = "Jefe", data = "what do ya want for nothing?"
        let mac = hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            mac,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq(b"abcdef", b"abcdef"));
        assert!(!constant_time_eq(b"abcdef", b"abcdeg"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }

    #[test]
    fn pairing_code_and_tokens_have_expected_shape() {
        let code = generate_pairing_code();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
        let t1 = generate_token_hex(16);
        let t2 = generate_token_hex(16);
        assert_eq!(t1.len(), 32);
        assert_ne!(t1, t2);
    }
}
