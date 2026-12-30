//! Independent red-team regression tests targeting scanCAD's local receiver,
//! protocol parser, package validator, and ZIP reader (authorized loopback only).
//!
//! Covers: Slowloris concurrency, oversized request/header lines, >64 headers,
//! duplicate Content-Length smuggling, invalid HTTP versions, pickup brute-force
//! lockout, CRLF client header rejection, pairing URI bounds/host injection,
//! cross-device nonce eviction isolation, manifest self-listing/duplicates/unlisted
//! archive stuffing, and central-directory vs local-header ZIP spoofing.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use scancad_project_store::{read_zip_store, write_zip_store, ArchiveEntry};
use scancad_transfer_protocol::{
    build_capture_package, unix_timestamp_secs, validate_capture_package, CapturePackageFile,
    LocalReceiver, NonceCache, PairingOffer, PairingRequest, ReceiverConfig, TransferClient,
    MAX_PAIRING_URI_LEN, PROTOCOL_VERSION,
};

fn tmp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("scancad_rt_{tag}_{nanos}_{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    d
}

fn raw_send(addr: &str, payload: &[u8]) -> String {
    let mut s = TcpStream::connect(addr).expect("connect");
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
    let _ = s.write_all(payload);
    let _ = s.flush();
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).to_string()
}

#[test]
fn receiver_blocks_malformed_smuggled_oversized_and_slowloris_inputs() {
    let inbox = tmp_dir("http_attacks");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .expect("start rx");
    let addr = rx.bound_addr();

    // 1. Slowloris: hold 1 idle socket open; /v1/status must still respond promptly.
    let mut slow = TcpStream::connect(&addr).expect("slow connect");
    let _ = slow.write_all(b"GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1\r\n");
    let _ = slow.flush();
    let client = TransferClient::new(&addr);
    let (st, body) = client
        .send_request("GET", "/v1/status", &[], &[])
        .expect("status must not block behind slow client");
    assert_eq!(st, 200, "unexpected body: {body}");
    drop(slow);

    // 2. Oversized request line -> 414.
    let long_uri = format!("GET /{} HTTP/1.1\r\nHost: x\r\n\r\n", "a".repeat(9000));
    let r = raw_send(&addr, long_uri.as_bytes());
    assert!(r.starts_with("HTTP/1.1 414"), "expected 414, got: {r}");

    // 3. Oversized header line -> 431.
    let long_hdr = format!(
        "GET /v1/status HTTP/1.1\r\nX-Huge: {}\r\n\r\n",
        "b".repeat(9000)
    );
    let r = raw_send(&addr, long_hdr.as_bytes());
    assert!(r.starts_with("HTTP/1.1 431"), "expected 431, got: {r}");

    // 4. Too many headers (>64) -> 431.
    let mut many_hdrs = String::from("GET /v1/status HTTP/1.1\r\n");
    for i in 0..70 {
        many_hdrs.push_str(&format!("X-H{i}: v\r\n"));
    }
    many_hdrs.push_str("\r\n");
    let r = raw_send(&addr, many_hdrs.as_bytes());
    assert!(r.starts_with("HTTP/1.1 431"), "expected 431, got: {r}");

    // 5. Duplicate Content-Length smuggling -> 400.
    let dup_cl = b"POST /v1/pair/request HTTP/1.1\r\nContent-Length: 2\r\nContent-Length: 20\r\n\r\n{}";
    let r = raw_send(&addr, dup_cl);
    assert!(r.starts_with("HTTP/1.1 400"), "expected 400, got: {r}");

    // 6. Invalid HTTP version -> 400.
    let bad_ver = b"GET /v1/status HTTP/9.9\r\n\r\n";
    let r = raw_send(&addr, bad_ver);
    assert!(r.starts_with("HTTP/1.1 400"), "expected 400, got: {r}");

    // 6b. Non-chunked Transfer-Encoding smuggling -> 501 (BUG-RT2-005).
    let te_gzip = b"POST /v1/pair/request HTTP/1.1\r\nTransfer-Encoding: gzip\r\nContent-Length: 2\r\n\r\n{}";
    let r = raw_send(&addr, te_gzip);
    assert!(r.starts_with("HTTP/1.1 501"), "expected 501, got: {r}");

    // 6c. Whitespace before header colon -> 400 (BUG-RT2-007).
    let ws_hdr = b"GET /v1/status HTTP/1.1\r\nContent-Length : 0\r\n\r\n";
    let r = raw_send(&addr, ws_hdr);
    assert!(r.starts_with("HTTP/1.1 400"), "expected 400, got: {r}");

    // 6d. Truncated header stream (EOF before blank line) -> empty reply (BUG-RT2-006).
    let mut partial = TcpStream::connect(&addr).expect("partial connect");
    let _ = partial.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = partial.write_all(b"GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1\r\n");
    let _ = partial.shutdown(std::net::Shutdown::Write);
    let mut partial_buf = Vec::new();
    let _ = partial.read_to_end(&mut partial_buf);
    assert!(partial_buf.is_empty(), "expected no response on mid-header EOF");

    // 7. CRLF header injection guard in client.
    let crlf_res = client.send_request(
        "GET",
        "/v1/status",
        &[("X-Test", "ok\r\nX-Evil: 1".to_string())],
        &[],
    );
    assert!(crlf_res.is_err());

    // 8. Concurrent burst stays responsive without hanging.
    let mut handles = Vec::new();
    for _ in 0..8 {
        let a = addr.clone();
        handles.push(thread::spawn(move || {
            TransferClient::new(&a)
                .send_request("GET", "/v1/status", &[], &[])
                .map(|(c, _)| c)
        }));
    }
    for h in handles {
        assert_eq!(h.join().unwrap().unwrap(), 200);
    }

    rx.stop();
    let _ = fs::remove_dir_all(&inbox);
}

#[test]
fn pickup_code_brute_force_purges_decision_after_five_misses() {
    let inbox = tmp_dir("pickup_lock");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .expect("start rx");
    let offer = rx.current_offer();
    let client = TransferClient::new(rx.bound_addr());
    let req = PairingRequest {
        protocol_version: PROTOCOL_VERSION.to_string(),
        device_id: "probe-01".to_string(),
        device_name: "Probe Phone".to_string(),
        model: "Test".to_string(),
        pairing_code: offer.pairing_code.clone(),
        requested_at_unix: unix_timestamp_secs(),
    };
    assert_eq!(client.request_pairing(&req).unwrap().0, 202);
    rx.approve_device("probe-01").unwrap();

    for i in 0..4 {
        let (c, _) = client.poll_pairing_with_code("probe-01", "000000").unwrap();
        if offer.pairing_code == "000000" {
            break;
        }
        assert_eq!(c, 403, "attempt {i}");
    }
    if offer.pairing_code != "000000" {
        let (c, _) = client.poll_pairing_with_code("probe-01", "000000").unwrap();
        assert_eq!(c, 429);
        // Even with the real code afterward, the decision must already be purged.
        let (c2, _) = client
            .poll_pairing_with_code("probe-01", &offer.pairing_code)
            .unwrap();
        assert_eq!(c2, 404);
    }
    rx.stop();
    let _ = fs::remove_dir_all(&inbox);
}

#[test]
fn pairing_uri_and_nonce_cache_resist_injection_and_eviction() {
    let oversized = format!(
        "scancad-pair://v1?v=scancad-transfer/v1&id=d1&host=127.0.0.1&port=47812&code=123456&exp=1999999999&name={}",
        "x".repeat(MAX_PAIRING_URI_LEN + 50)
    );
    assert!(PairingOffer::from_qr_uri(&oversized).is_err());

    let evil_host = "scancad-pair://v1?v=scancad-transfer/v1&id=d1&host=127.0.0.1%40evil.example&port=47812&code=123456&exp=1999999999";
    assert!(PairingOffer::from_qr_uri(evil_host).is_err());

    // Duplicate query key parameter pollution must be rejected (BUG-RT2-009).
    let dup_key = "scancad-pair://v1?v=scancad-transfer/v1&id=d1&host=127.0.0.1&port=47812&code=111111&code=222222&exp=1999999999";
    assert!(PairingOffer::from_qr_uri(dup_key).is_err());

    // Per-device nonce cache: flooding device B must not evict device A's active nonce.
    let mut cache = NonceCache::new();
    let now = 1_700_000_000u64;
    assert!(cache.check_and_insert("dev-a", "nonce-a-0001", now));
    for i in 0..600 {
        assert!(cache.check_and_insert("dev-b", &format!("nonce-b-{i:06}"), now));
    }
    assert!(!cache.check_and_insert("dev-a", "nonce-a-0001", now + 1));
}

#[test]
fn package_and_zip_reject_unlisted_entries_self_collision_and_cd_mismatch() {
    let dir = tmp_dir("zip_tamper");
    let pkg = dir.join("unlisted.scancadcap.zip");
    let meta = CapturePackageFile {
        relative_path: "images/a.pgm".to_string(),
        piece_name: "A".to_string(),
        piece_kind: "Other".to_string(),
        calibration_status: "UNCALIBRATED".to_string(),
        sha256: String::new(),
        byte_len: 0,
        exif_orientation: 1,
    };
    let good_manifest = build_capture_package(
        &pkg,
        "p1",
        "Proj",
        "Phone",
        10,
        "",
        &[(meta, b"P5\n1 1\n255\n\x42".to_vec())],
    )
    .unwrap();
    // Re-pack with an unlisted smuggled entry.
    let stuffed = dir.join("stuffed.scancadcap.zip");
    write_zip_store(
        &stuffed,
        &[
            ArchiveEntry {
                relative_path: "manifest.json".to_string(),
                bytes: good_manifest.to_json().into_bytes(),
            },
            ArchiveEntry {
                relative_path: "images/a.pgm".to_string(),
                bytes: b"P5\n1 1\n255\n\x42".to_vec(),
            },
            ArchiveEntry {
                relative_path: "images/smuggled.txt".to_string(),
                bytes: b"surprise".to_vec(),
            },
        ],
    )
    .unwrap();
    assert!(validate_capture_package(&stuffed)
        .unwrap_err()
        .contains("unlisted"));

    // Central-directory name spoofing must fail read_zip_store.
    let spoof = dir.join("spoof.zip");
    write_zip_store(
        &spoof,
        &[ArchiveEntry {
            relative_path: "images/a.txt".to_string(),
            bytes: b"hello".to_vec(),
        }],
    )
    .unwrap();
    let mut raw = fs::read(&spoof).unwrap();
    if let Some(pos) = raw.windows(4).position(|w| w == [0x50, 0x4b, 0x01, 0x02]) {
        // Flip last byte of CD filename ("images/a.txt" -> "images/a.txu").
        let name_start = pos + 46;
        raw[name_start + 11] = b'u';
        fs::write(&spoof, &raw).unwrap();
        assert!(read_zip_store(&spoof)
            .unwrap_err()
            .to_string()
            .contains("mismatch"));
    }

    // Stripped EOCD after valid central directory must fail read_zip_store (BUG-RT2-001).
    let no_eocd = dir.join("no_eocd.zip");
    write_zip_store(
        &no_eocd,
        &[ArchiveEntry {
            relative_path: "images/a.txt".to_string(),
            bytes: b"hello".to_vec(),
        }],
    )
    .unwrap();
    let raw_full = fs::read(&no_eocd).unwrap();
    if let Some(eocd_pos) = raw_full.windows(4).position(|w| w == [0x50, 0x4b, 0x05, 0x06]) {
        fs::write(&no_eocd, &raw_full[..eocd_pos]).unwrap();
        assert!(read_zip_store(&no_eocd)
            .unwrap_err()
            .to_string()
            .contains("End-of-Central-Directory"));
    }

    // Duplicate asset path in build_capture_package must be rejected (BUG-RT2-003).
    let dup_meta = CapturePackageFile {
        relative_path: "images/dup.pgm".to_string(),
        piece_name: "Dup".to_string(),
        piece_kind: "Other".to_string(),
        calibration_status: "UNCALIBRATED".to_string(),
        sha256: String::new(),
        byte_len: 0,
        exif_orientation: 1,
    };
    let dup_res = build_capture_package(
        &dir.join("dup.scancadcap.zip"),
        "p1",
        "Proj",
        "Phone",
        10,
        "",
        &[
            (dup_meta.clone(), b"P5\n1 1\n255\n\x01".to_vec()),
            (dup_meta, b"P5\n1 1\n255\n\x02".to_vec()),
        ],
    );
    assert!(dup_res.unwrap_err().contains("Duplicate asset path"));

    let _ = fs::remove_dir_all(&dir);
}
