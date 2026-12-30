//! Independent security, boundary, fuzz-style, and concurrency test suite for `scancad-transfer-protocol`.
//!
//! Run on a native host with Rust:
//!   cargo test -p scancad-transfer-protocol --test security_hardening

use std::fs;
use std::path::PathBuf;
use std::thread;

use scancad_capture::sha256_hex;
use scancad_transfer_protocol::{
    sanitize_filename, unix_timestamp_secs, ImageTransferMeta, LocalReceiver, PairingOffer,
    PairingRequest, ReceiverConfig, TransferClient, PROTOCOL_VERSION,
};

fn tmp_inbox(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("scancad_sec_{tag}_{nanos}_{}", std::process::id()))
}

#[test]
fn refuses_unencrypted_lan_bind_by_default() {
    let cfg = ReceiverConfig {
        bind_addr: "0.0.0.0:0".to_string(),
        inbox_dir: tmp_inbox("lan"),
        require_tls_for_lan: true,
        tls_terminator_configured: false,
        tls_fingerprint_sha256: String::new(),
        ..ReceiverConfig::default()
    };
    let err = match LocalReceiver::start(cfg) {
        Ok(_) => panic!("unencrypted LAN bind must be rejected"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("Refusing unencrypted LAN bind"));
}

#[test]
fn rejects_chunked_encoding_and_oversized_pair_request() {
    let inbox = tmp_inbox("caps");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .unwrap();
    let client = TransferClient::new(rx.bound_addr());

    let (code, _) = client
        .send_request(
            "POST",
            "/v1/pair/request",
            &[("Transfer-Encoding", "chunked".to_string())],
            b"{}",
        )
        .unwrap();
    assert_eq!(code, 501);

    // Oversized pair request (>16 KiB) rejected before parsing.
    let big = vec![b'a'; 20 * 1024];
    let (code, _) = client
        .send_request("POST", "/v1/pair/request", &[], &big)
        .unwrap();
    assert_eq!(code, 413);

    // GET route carrying body rejected cleanly.
    let (code, _) = client
        .send_request("GET", "/v1/status", &[], b"unexpected")
        .unwrap();
    assert_eq!(code, 413);

    rx.stop();
    let _ = fs::remove_dir_all(&inbox);
}

#[test]
fn rotates_pairing_code_after_five_failed_attempts() {
    let inbox = tmp_inbox("bruteforce");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .unwrap();
    let client = TransferClient::new(rx.bound_addr());
    let initial = rx.current_offer().pairing_code;
    let wrong = if initial == "000000" {
        "999999".to_string()
    } else {
        "000000".to_string()
    };

    for attempt in 1..=5 {
        let req = PairingRequest {
            protocol_version: PROTOCOL_VERSION.to_string(),
            device_id: format!("att-{attempt}"),
            device_name: "Attacker".to_string(),
            model: "Unknown".to_string(),
            pairing_code: wrong.clone(),
            requested_at_unix: unix_timestamp_secs(),
        };
        let (code, _) = client.request_pairing(&req).unwrap();
        if attempt < 5 {
            assert_eq!(code, 403);
        } else {
            assert_eq!(code, 429);
        }
    }
    rx.stop();
    let _ = fs::remove_dir_all(&inbox);
}

#[test]
fn rejects_malformed_fuzz_pairing_uris_and_filenames() {
    let bad_uris = [
        "",
        "http://192.168.1.1:47812",
        "scancad-pair://v1?",
        "scancad-pair://v1?v=wrong&id=a&host=1.1.1.1&port=1&code=123456&exp=9",
        "scancad-pair://v1?v=scancad-transfer/v1&id=a&host=1.1.1.1&port=0&code=123456&exp=9",
        "scancad-pair://v1?v=scancad-transfer/v1&id=a&host=1.1.1.1&port=70000&code=123456&exp=9",
        "scancad-pair://v1?v=scancad-transfer/v1&id=a&host=1.1.1.1&port=47812&code=12ab56&exp=9",
        "scancad-pair://v1?%ZZ=bad",
    ];
    for uri in bad_uris {
        assert!(PairingOffer::from_qr_uri(uri).is_err(), "expected err for {uri}");
    }

    let bad_names = [
        "",
        "..",
        "../secret.jpg",
        "a/b.jpg",
        "a\\b.jpg",
        "C:evil.jpg",
        "bad\0name.jpg",
        "...",
    ];
    for name in bad_names {
        assert!(sanitize_filename(name).is_err(), "expected err for {name:?}");
    }
    let long_name = format!("{}.jpg", "x".repeat(200));
    assert!(sanitize_filename(&long_name).is_err());
}

#[test]
fn concurrent_uploads_keep_all_originals_without_collision_loss() {
    let inbox = tmp_inbox("conc");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .unwrap();
    let addr = rx.bound_addr();
    let offer = rx.current_offer();
    let c0 = TransferClient::new(&addr);
    let req = PairingRequest {
        protocol_version: PROTOCOL_VERSION.to_string(),
        device_id: "conc-phone".to_string(),
        device_name: "Conc Phone".to_string(),
        model: "Sim".to_string(),
        pairing_code: offer.pairing_code,
        requested_at_unix: unix_timestamp_secs(),
    };
    assert_eq!(c0.request_pairing(&req).unwrap().0, 202);
    let dev = rx.approve_device("conc-phone").unwrap();

    let mut handles = Vec::new();
    for i in 0..4 {
        let a = addr.clone();
        let secret = dev.shared_secret_hex.clone();
        handles.push(thread::spawn(move || {
            let body = format!("P5\n2 2\n255\n{}{}{}{}", i, i, i, i).into_bytes();
            let meta = ImageTransferMeta {
                project_id: "batch".to_string(),
                piece_name: format!("Piece {i}"),
                piece_kind: "FrontBodice".to_string(),
                filename: "same_name.pgm".to_string(),
                mime_type: "image/x-portable-graymap".to_string(),
                sha256: sha256_hex(&body),
                calibration_status: "UNCALIBRATED".to_string(),
                capture_timestamp_unix: unix_timestamp_secs(),
                exif_orientation: 1,
                notes: String::new(),
            };
            TransferClient::new(a)
                .upload_image("conc-phone", &secret, &meta, &body)
                .unwrap()
                .0
        }));
    }
    for h in handles {
        assert_eq!(h.join().unwrap(), 200);
    }
    assert_eq!(rx.received_transfers().len(), 4);
    let unique_paths: std::collections::HashSet<_> = rx
        .received_transfers()
        .into_iter()
        .map(|t| t.saved_path)
        .collect();
    assert_eq!(unique_paths.len(), 4);

    rx.stop();
    let _ = fs::remove_dir_all(&inbox);
}
