#![forbid(unsafe_code)]
//! Versioned local-LAN pairing, authenticated transfer protocol, and verified
//! `.scancadcap.zip` package exchange between **scanCAD Capture** (Android) and
//! **scanCAD Desktop** (Windows/Ubuntu).
//!
//! Security notes:
//! - Desktop listener is disabled by default and binds strictly to the user-selected address.
//! - Every pairing requires explicit desktop approval (never auto-approved).
//! - Requests use RFC 2104 HMAC-SHA256 over method, path, timestamp, nonce, and body SHA-256,
//!   with constant-time verification, ±300s timestamp window, and bounded nonce replay cache.
//! - Transport encryption note: std-only builds enforce authenticated HMAC-SHA256 framing and
//!   carry `tls_fingerprint_sha256` in pairing offers so native builds binding `rustls`/OS TLS
//!   pin the exact server certificate without altering the protocol contract.

pub mod crypto;
pub mod package;
pub mod protocol;
pub mod receiver;
pub mod tls;

pub use crypto::{
    constant_time_eq, generate_pairing_code, generate_token_hex, hmac_sha256, hmac_sha256_hex,
    hex_encode, unix_timestamp_secs,
};
pub use package::{
    build_capture_package, extract_capture_package_verified, validate_capture_package,
    CapturePackageFile, CapturePackageManifest, PackageValidationReport,
    PACKAGE_EXTENSION, PACKAGE_MANIFEST_NAME,
};
pub use protocol::{
    build_signed_headers, sanitize_filename, unique_non_colliding_path, verify_signed_request,
    AuthHeaders, ImageTransferMeta, NonceCache, PairingDecision, PairingOffer, PairingRequest,
    SignedRequestInput, TrustedDevice, MAX_IMAGE_TRANSFER_BYTES, MAX_PACKAGE_TRANSFER_BYTES,
    MAX_REQUEST_BODY_BYTES, MAX_TIMESTAMP_SKEW_SECS, PROTOCOL_VERSION,
};
pub use receiver::{
    LocalReceiver, PendingPairEntry, ReceiverConfig, ReceiverError, ReceivedTransfer,
    TransferClient,
};
pub use tls::{compute_cert_fingerprint_sha256, is_valid_sha256_pin, TlsIdentity, TlsMode};
