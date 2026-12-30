//! Independent end-to-end tests covering all 14 pairing, TLS, credential,
//! recovery, corruption, duplication, and restart scenarios.
//!
//! Run std-only loopback + protocol tests:
//!   cargo test -p scancad-transfer-protocol --test end_to_end_tls_and_recovery
//!
//! Run with real maintained Rust TLS (`rustls 0.23` TLS 1.3/1.2 + self-signed ECDSA P-256):
//!   cargo test -p scancad-transfer-protocol --features tls-self-signed --test end_to_end_tls_and_recovery

use std::fs;
use std::io::Write;
use std::net::TcpStream;
use std::path::PathBuf;

use scancad_capture::sha256_hex;
use scancad_transfer_protocol::{
    build_signed_headers, unix_timestamp_secs, ImageTransferMeta, LocalReceiver, PairingDecision,
    PairingRequest, ReceiverConfig, SignedRequestInput, TlsMode, TransferClient,
    MAX_TIMESTAMP_SKEW_SECS, PROTOCOL_VERSION,
};

fn tmp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("scancad_e2e_tls_{tag}_{nanos}_{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    d
}

fn sample_meta(bytes: &[u8], filename: &str) -> ImageTransferMeta {
    ImageTransferMeta {
        project_id: "qa-proj".to_string(),
        piece_name: "Collar".to_string(),
        piece_kind: "Collar".to_string(),
        filename: filename.to_string(),
        mime_type: "image/x-portable-graymap".to_string(),
        sha256: sha256_hex(bytes),
        calibration_status: "UNCALIBRATED".to_string(),
        capture_timestamp_unix: unix_timestamp_secs(),
        exif_orientation: 1,
        notes: String::new(),
    }
}

fn pair_phone(rx: &LocalReceiver, client: &TransferClient, device_id: &str) -> String {
    let offer = rx.current_offer();
    let req = PairingRequest {
        protocol_version: PROTOCOL_VERSION.to_string(),
        device_id: device_id.to_string(),
        device_name: "Galaxy M20 Test".to_string(),
        model: "SM-M205F".to_string(),
        pairing_code: offer.pairing_code.clone(),
        requested_at_unix: unix_timestamp_secs(),
    };
    assert_eq!(client.request_pairing(&req).unwrap().0, 202);
    rx.approve_device(device_id).unwrap();
    let (status, body) = client
        .poll_pairing_with_code(device_id, &offer.pairing_code)
        .unwrap();
    assert_eq!(status, 200);
    PairingDecision::from_json(&body)
        .unwrap()
        .shared_secret_hex
        .unwrap()
}

#[test]
fn pairing_success_wrong_code_and_expired_code() {
    let inbox = tmp_dir("pair_codes");
    // 1. Successful pairing + wrong code rejection.
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        pairing_ttl_secs: 120,
        ..ReceiverConfig::default()
    })
    .unwrap();
    let client = TransferClient::new(rx.bound_addr());
    let valid_code = rx.current_offer().pairing_code;
    let bad_code = if valid_code == "123456" { "654321" } else { "123456" };
    let bad_req = PairingRequest {
        protocol_version: PROTOCOL_VERSION.to_string(),
        device_id: "m20-bad".to_string(),
        device_name: "Bad".to_string(),
        model: "SM-M205F".to_string(),
        pairing_code: bad_code.to_string(),
        requested_at_unix: unix_timestamp_secs(),
    };
    assert_eq!(client.request_pairing(&bad_req).unwrap().0, 403);
    let _secret = pair_phone(&rx, &client, "m20-ok");
    rx.stop();

    // 2. Expired pairing code (TTL = 0s, wait slightly >1s so unix_secs advances).
    let mut rx_exp = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        pairing_ttl_secs: 0,
        ..ReceiverConfig::default()
    })
    .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let client_exp = TransferClient::new(rx_exp.bound_addr());
    let exp_req = PairingRequest {
        protocol_version: PROTOCOL_VERSION.to_string(),
        device_id: "m20-exp".to_string(),
        device_name: "Expired".to_string(),
        model: "SM-M205F".to_string(),
        pairing_code: rx_exp.current_offer().pairing_code,
        requested_at_unix: unix_timestamp_secs(),
    };
    assert_eq!(client_exp.request_pairing(&exp_req).unwrap().0, 403);
    rx_exp.stop();

    let _ = fs::remove_dir_all(&inbox);
}

#[test]
fn unauthorized_revoked_replay_corrupted_and_duplicate_transfers() {
    let inbox = tmp_dir("auth_dup");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .unwrap();
    let client = TransferClient::new(rx.bound_addr());
    let img = b"P5\n2 2\n255\n\x10\x20\x30\x40".to_vec();
    let meta = sample_meta(&img, "collar.pgm");

    // Unauthorized device rejected pre-buffer.
    assert_eq!(
        client
            .upload_image("ghost-phone", &"ab".repeat(32), &meta, &img)
            .unwrap()
            .0,
        401
    );

    let secret = pair_phone(&rx, &client, "m20-1");

    // Replay attack (exact same nonce & signature reused).
    let now = unix_timestamp_secs();
    let auth = build_signed_headers(
        "m20-1",
        &secret,
        &SignedRequestInput {
            method: "POST",
            path: "/v1/transfer/image",
            timestamp_unix: now,
            nonce: "replay-fixed-nonce-1",
            body: &img,
        },
    );
    let headers = vec![
        ("X-ScanCAD-Version", auth.protocol_version),
        ("X-ScanCAD-Device", auth.device_id),
        ("X-ScanCAD-Timestamp", auth.timestamp_unix.to_string()),
        ("X-ScanCAD-Nonce", auth.nonce),
        ("X-ScanCAD-Body-Sha256", auth.body_sha256),
        ("X-ScanCAD-Signature", auth.signature_hex),
        ("X-ScanCAD-Meta", meta.to_json().replace('"', "%22").replace(' ', "%20")),
    ];
    let (s1, _) = client
        .send_request("POST", "/v1/transfer/image", &headers, &img)
        .unwrap();
    let (s2, _) = client
        .send_request("POST", "/v1/transfer/image", &headers, &img)
        .unwrap();
    assert_eq!(s1, 200);
    assert_eq!(s2, 401);

    // Stale timestamp outside ±300s skew window rejected.
    let stale = build_signed_headers(
        "m20-1",
        &secret,
        &SignedRequestInput {
            method: "POST",
            path: "/v1/transfer/image",
            timestamp_unix: now.saturating_sub(MAX_TIMESTAMP_SKEW_SECS + 60),
            nonce: "stale-nonce-1234",
            body: &img,
        },
    );
    let stale_headers = vec![
        ("X-ScanCAD-Version", stale.protocol_version),
        ("X-ScanCAD-Device", stale.device_id),
        ("X-ScanCAD-Timestamp", stale.timestamp_unix.to_string()),
        ("X-ScanCAD-Nonce", stale.nonce),
        ("X-ScanCAD-Body-Sha256", stale.body_sha256),
        ("X-ScanCAD-Signature", stale.signature_hex),
        ("X-ScanCAD-Meta", meta.to_json().replace('"', "%22").replace(' ', "%20")),
    ];
    assert_eq!(
        client
            .send_request("POST", "/v1/transfer/image", &stale_headers, &img)
            .unwrap()
            .0,
        401
    );

    // Corrupted photograph (bytes altered relative to meta SHA-256) rejected with 422.
    let mut bad_bytes = img.clone();
    bad_bytes[bad_bytes.len() - 1] ^= 0xFF;
    assert_eq!(
        client.upload_image("m20-1", &secret, &meta, &bad_bytes).unwrap().0,
        422
    );

    // Duplicate transfer preserves both originals with distinct non-colliding paths.
    assert_eq!(
        client.upload_image("m20-1", &secret, &meta, &img).unwrap().0,
        200
    );
    let txs = rx.received_transfers();
    assert_eq!(txs.len(), 2);
    assert_ne!(txs[0].saved_path, txs[1].saved_path);

    // Revocation blocks immediately.
    rx.revoke_device("m20-1").unwrap();
    assert_eq!(
        client.upload_image("m20-1", &secret, &meta, &img).unwrap().0,
        403
    );

    rx.stop();
    let _ = fs::remove_dir_all(&inbox);
}

#[test]
fn interrupted_transfer_and_receiver_shutdown_restart() {
    let inbox = tmp_dir("interrupt_restart");
    let mut rx1 = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .unwrap();
    let addr1 = rx1.bound_addr();
    let client1 = TransferClient::new(&addr1);
    let secret1 = pair_phone(&rx1, &client1, "m20-res");

    // Simulate interrupted TCP upload (claims 1024 bytes, disconnects after 12 bytes).
    {
        let mut raw = TcpStream::connect(&addr1).unwrap();
        let partial = format!(
            "POST /v1/transfer/image HTTP/1.1\r\nHost: {addr1}\r\nContent-Length: 1024\r\nX-ScanCAD-Device: m20-res\r\nX-ScanCAD-Timestamp: {}\r\n\r\npartialbytes",
            unix_timestamp_secs()
        );
        raw.write_all(partial.as_bytes()).unwrap();
        let _ = raw.flush();
    }
    std::thread::sleep(std::time::Duration::from_millis(80));
    assert_eq!(rx1.received_transfers().len(), 0);

    // Valid transfer still succeeds immediately after interrupted connection.
    let img = b"P5\n2 2\n255\n\x01\x02\x03\x04".to_vec();
    let meta = sample_meta(&img, "after_drop.pgm");
    assert_eq!(
        client1.upload_image("m20-res", &secret1, &meta, &img).unwrap().0,
        200
    );

    // Clean shutdown and restart on fresh receiver state invalidates old session cleanly.
    rx1.stop();
    assert!(client1.send_request("GET", "/v1/status", &[], &[]).is_err());

    let mut rx2 = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .unwrap();
    let client2 = TransferClient::new(rx2.bound_addr());
    assert_eq!(client2.send_request("GET", "/v1/status", &[], &[]).unwrap().0, 200);
    assert_eq!(
        client2.upload_image("m20-res", &secret1, &meta, &img).unwrap().0,
        401
    );
    let secret2 = pair_phone(&rx2, &client2, "m20-res");
    assert_eq!(
        client2.upload_image("m20-res", &secret2, &meta, &img).unwrap().0,
        200
    );
    rx2.stop();

    let _ = fs::remove_dir_all(&inbox);
}

#[cfg(not(feature = "tls-rustls"))]
#[test]
fn rustls_mode_fails_closed_when_feature_disabled() {
    let inbox = tmp_dir("nocfg_tls");
    let res = LocalReceiver::start(ReceiverConfig {
        bind_addr: "127.0.0.1:0".to_string(),
        inbox_dir: inbox.clone(),
        tls_mode: TlsMode::RustlsSelfSigned {
            cert_dir: inbox.join("certs"),
            dns_and_ip_sans: vec!["localhost".to_string()],
        },
        ..ReceiverConfig::default()
    });
    assert!(res.is_err());
    let _ = fs::remove_dir_all(&inbox);
}

#[cfg(feature = "tls-self-signed")]
#[test]
fn rustls_pinned_handshake_wrong_cert_rotation_and_plaintext_rejection() {
    let inbox = tmp_dir("real_tls");
    let cert_dir = inbox.join("certs");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        bind_addr: "127.0.0.1:0".to_string(),
        inbox_dir: inbox.clone(),
        tls_mode: TlsMode::RustlsSelfSigned {
            cert_dir: cert_dir.clone(),
            dns_and_ip_sans: vec!["localhost".to_string(), "127.0.0.1".to_string()],
        },
        ..ReceiverConfig::default()
    })
    .unwrap();
    assert!(rx.is_tls_active());
    let pin1 = rx.active_tls_fingerprint();
    assert_eq!(pin1.len(), 64);

    let client = TransferClient::new(rx.bound_addr());

    // 1. Matching SHA-256 leaf pin succeeds over real TLS 1.2/1.3.
    let (status, body) = client
        .send_request_tls_pinned("localhost", &pin1, "GET", "/v1/status", &[], &[])
        .unwrap();
    assert_eq!(status, 200);
    assert!(body.contains("\"tls_configured\":true"));

    // 2. Wrong certificate pin fails closed during TLS handshake.
    let wrong_pin = "0".repeat(64);
    assert!(client
        .send_request_tls_pinned("localhost", &wrong_pin, "GET", "/v1/status", &[], &[])
        .is_err());

    // 3. Plaintext HTTP client is rejected by the TLS listener.
    assert!(client.send_request("GET", "/v1/status", &[], &[]).is_err());

    rx.stop();

    // 4. Certificate rotation produces a brand-new pin and rejects the old pin.
    let rotated = scancad_transfer_protocol::tls::rustls_backend::rotate_self_signed(
        &cert_dir,
        &["localhost".to_string(), "127.0.0.1".to_string()],
    )
    .unwrap();
    let pin2 = rotated.identity.fingerprint_sha256;
    assert_ne!(pin1, pin2);

    let mut rx2 = LocalReceiver::start(ReceiverConfig {
        bind_addr: "127.0.0.1:0".to_string(),
        inbox_dir: inbox.clone(),
        tls_mode: TlsMode::RustlsSelfSigned {
            cert_dir,
            dns_and_ip_sans: vec!["localhost".to_string(), "127.0.0.1".to_string()],
        },
        ..ReceiverConfig::default()
    })
    .unwrap();
    let client2 = TransferClient::new(rx2.bound_addr());
    assert!(client2
        .send_request_tls_pinned("localhost", &pin1, "GET", "/v1/status", &[], &[])
        .is_err());
    assert_eq!(
        client2
            .send_request_tls_pinned("localhost", &pin2, "GET", "/v1/status", &[], &[])
            .unwrap()
            .0,
        200
    );
    rx2.stop();

    let _ = fs::remove_dir_all(&inbox);
}
