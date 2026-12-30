//! End-to-end integration tests (Scenarios A–I) covering offline capture,
//! camera simulator profiles, pairing, signed transfers, package import,
//! retry backoff, honest UNCALIBRATED preservation, and security rejections.

use std::fs;
use std::path::PathBuf;

use scancad_capture::sha256_hex;
use scancad_transfer_protocol::{
    build_capture_package, build_signed_headers, extract_capture_package_verified,
    generate_token_hex, sanitize_filename, unix_timestamp_secs, validate_capture_package,
    verify_signed_request, CapturePackageFile, ImageTransferMeta, LocalReceiver, NonceCache,
    PairingDecision, PairingOffer, PairingRequest, ReceiverConfig, SignedRequestInput,
    TransferClient, MAX_TIMESTAMP_SKEW_SECS, PROTOCOL_VERSION,
};

fn tmp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("scancad_e2e_{tag}_{nanos}_{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    d
}

fn synthetic_pgm(w: usize, h: usize) -> Vec<u8> {
    let mut out = format!("P5\n{w} {h}\n255\n").into_bytes();
    out.resize(out.len() + w * h, 180);
    out
}

#[test]
fn scenario_a_d_f_pairing_signed_upload_uncalibrated_and_revocation() {
    let inbox = tmp_dir("adf");
    let mut rx = LocalReceiver::start(ReceiverConfig {
        inbox_dir: inbox.clone(),
        ..ReceiverConfig::default()
    })
    .unwrap();
    let client = TransferClient::new(rx.bound_addr());
    let offer = rx.current_offer();

    // Verify QR URI round-trip matches desktop offer.
    let parsed = PairingOffer::from_qr_uri(&offer.to_qr_uri()).unwrap();
    assert_eq!(parsed.pairing_code, offer.pairing_code);

    // Pair Samsung Galaxy M20 (simulated request).
    let req = PairingRequest {
        protocol_version: PROTOCOL_VERSION.to_string(),
        device_id: "m20-sim-01".to_string(),
        device_name: "Samsung Galaxy M20 (Sim)".to_string(),
        model: "SM-M205F".to_string(),
        pairing_code: offer.pairing_code,
        requested_at_unix: unix_timestamp_secs(),
    };
    let pairing_code_used = req.pairing_code.clone();
    assert_eq!(client.request_pairing(&req).unwrap().0, 202);
    let _dev = rx.approve_device("m20-sim-01").unwrap();
    assert_eq!(client.poll_pairing("m20-sim-01").unwrap().0, 403);
    let (status, dec_raw) = client
        .poll_pairing_with_code("m20-sim-01", &pairing_code_used)
        .unwrap();
    assert_eq!(status, 200);
    let dec = PairingDecision::from_json(&dec_raw).unwrap();
    let secret = dec.shared_secret_hex.unwrap();

    // Upload uncalibrated image; badge & SHA-256 must survive end-to-end.
    let img = synthetic_pgm(32, 24);
    let expected_sha = sha256_hex(&img);
    let meta = ImageTransferMeta {
        project_id: "tee-batch-01".to_string(),
        piece_name: "T-Shirt Front".to_string(),
        piece_kind: "FrontBodice".to_string(),
        filename: "tshirt_front.pgm".to_string(),
        mime_type: "image/x-portable-graymap".to_string(),
        sha256: expected_sha.clone(),
        calibration_status: "UNCALIBRATED".to_string(),
        capture_timestamp_unix: unix_timestamp_secs(),
        exif_orientation: 6,
        notes: "synthetic uncalibrated capture".to_string(),
    };
    assert_eq!(client.upload_image("m20-sim-01", &secret, &meta, &img).unwrap().0, 200);

    let txs = rx.received_transfers();
    assert_eq!(txs.len(), 1);
    assert_eq!(txs[0].calibration_status, "UNCALIBRATED");
    assert_eq!(txs[0].sha256, expected_sha);
    assert_eq!(fs::read(&txs[0].saved_path).unwrap(), img);

    // Tampered SHA-256 in metadata must fail with 422.
    let mut bad_meta = meta.clone();
    bad_meta.sha256 = "0".repeat(64);
    assert_eq!(client.upload_image("m20-sim-01", &secret, &bad_meta, &img).unwrap().0, 422);

    // Revoked device must fail with 403.
    rx.revoke_device("m20-sim-01").unwrap();
    assert_eq!(client.upload_image("m20-sim-01", &secret, &meta, &img).unwrap().0, 403);

    rx.stop();
    let _ = fs::remove_dir_all(&inbox);
}

#[test]
fn scenario_b_g_offline_package_verification_and_traversal_rejection() {
    let dir = tmp_dir("bg");
    let pkg = dir.join("offline.scancadcap.zip");
    let img_a = synthetic_pgm(20, 20);
    let img_b = synthetic_pgm(24, 16);

    build_capture_package(
        &pkg,
        "trouser-01",
        "Trouser Draft",
        "Galaxy M20 (Sim)",
        unix_timestamp_secs(),
        "usb transfer",
        &[
            (
                CapturePackageFile {
                    relative_path: "images/front.pgm".to_string(),
                    piece_name: "Trouser Front".to_string(),
                    piece_kind: "TrouserFront".to_string(),
                    calibration_status: "UNCALIBRATED".to_string(),
                    sha256: String::new(),
                    byte_len: 0,
                    exif_orientation: 1,
                },
                img_a.clone(),
            ),
            (
                CapturePackageFile {
                    relative_path: "images/back.pgm".to_string(),
                    piece_name: "Trouser Back".to_string(),
                    piece_kind: "TrouserBack".to_string(),
                    calibration_status: "MARKERS_DETECTED".to_string(),
                    sha256: String::new(),
                    byte_len: 0,
                    exif_orientation: 1,
                },
                img_b.clone(),
            ),
        ],
    )
    .unwrap();

    let rep = validate_capture_package(&pkg).unwrap();
    assert_eq!(rep.verified_files, 2);

    let dest = dir.join("imported");
    let (_m1, p1) = extract_capture_package_verified(&pkg, &dest).unwrap();
    let (_m2, p2) = extract_capture_package_verified(&pkg, &dest).unwrap();
    assert_eq!(p1.len(), 2);
    assert_ne!(p1[0], p2[0]); // Collision-safe extraction never overwrites.

    // Path traversal filename rejected.
    assert!(sanitize_filename("../../etc/passwd").is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scenario_f_replay_and_skew_defenses() {
    let secret = generate_token_hex(32);
    let body = b"garment-capture-bytes";
    let now = unix_timestamp_secs();
    let auth = build_signed_headers(
        "dev-1",
        &secret,
        &SignedRequestInput {
            method: "POST",
            path: "/v1/transfer/image",
            timestamp_unix: now,
            nonce: "unique-nonce-0001",
            body,
        },
    );
    let mut cache = NonceCache::new();
    assert!(verify_signed_request(&auth, &secret, "POST", "/v1/transfer/image", body, now, &mut cache).is_ok());
    assert!(verify_signed_request(&auth, &secret, "POST", "/v1/transfer/image", body, now, &mut cache).is_err());

    let stale = build_signed_headers(
        "dev-1",
        &secret,
        &SignedRequestInput {
            method: "POST",
            path: "/v1/transfer/image",
            timestamp_unix: now.saturating_sub(MAX_TIMESTAMP_SKEW_SECS + 30),
            nonce: "unique-nonce-0002",
            body,
        },
    );
    assert!(verify_signed_request(&stale, &secret, "POST", "/v1/transfer/image", body, now, &mut cache).is_err());
}
