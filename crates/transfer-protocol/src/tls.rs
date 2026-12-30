//! Maintained Rust TLS configuration and certificate-pinning utilities (`rustls 0.23`).
//!
//! Design goals:
//! - Zero `unsafe` code (`#![forbid(unsafe_code)]` inherited from crate root).
//! - Explicitly enables **TLS 1.3 and TLS 1.2** so **Android API 28 (Samsung Galaxy M20)**
//!   connects reliably while Android 10+ (API 29+) negotiates TLS 1.3.
//! - Computes the exact lowercase 64-hex SHA-256 digest of the leaf X.509 DER certificate,
//!   matching Android `MessageDigest.getInstance("SHA-256").digest(leaf.encoded)` byte-for-byte.
//! - Uses `rustls::crypto::ring::default_provider()` explicitly per `ServerConfig` (never
//!   panics on repeated initialization across tests or desktop receiver restarts).
//! - Self-signed certificates (behind `tls-self-signed`) are written atomically with `0600`
//!   permissions on Unix private keys and support explicit operator-triggered rotation.

use std::path::PathBuf;

use scancad_capture::sha256_hex;

/// TLS listener mode selected for `LocalReceiver`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TlsMode {
    /// Allows loopback (`127.0.0.1` / `::1`) ONLY. Refuses non-loopback LAN binds fail-closed.
    #[default]
    DisabledLoopbackOnly,
    /// Listener sits behind an external TLS terminator (`rustls` / nginx / OS TLS) whose leaf
    /// certificate SHA-256 matches `fingerprint_sha256` (64 hex characters).
    ExternalTerminator { fingerprint_sha256: String },
    /// Built-in `rustls` TLS listener using operator-supplied PEM certificate chain and private key.
    /// Requires compiling `scancad-transfer-protocol` with `--features tls-rustls`.
    RustlsPem {
        cert_path: PathBuf,
        key_path: PathBuf,
    },
    /// Built-in `rustls` TLS listener generating/loading a persistent ECDSA P-256 self-signed
    /// certificate stored in `cert_dir`. Requires `--features tls-self-signed`.
    RustlsSelfSigned {
        cert_dir: PathBuf,
        dns_and_ip_sans: Vec<String>,
    },
}

/// Validates that `pin` is exactly 64 ASCII hexadecimal characters (SHA-256 digest).
pub fn is_valid_sha256_pin(pin: &str) -> bool {
    let trimmed = pin.trim();
    trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit())
}

/// Computes the lowercase 64-hex SHA-256 fingerprint of an X.509 DER-encoded leaf certificate.
/// Matches Android `MessageDigest.getInstance("SHA-256").digest(leaf.encoded)` identically.
pub fn compute_cert_fingerprint_sha256(leaf_der: &[u8]) -> String {
    sha256_hex(leaf_der)
}

/// Public summary of the active desktop TLS identity (never exposes private key bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsIdentity {
    pub fingerprint_sha256: String,
    pub cert_path: Option<PathBuf>,
    pub tls_versions_supported: Vec<String>,
    pub backend: String,
}

#[cfg(feature = "tls-rustls")]
pub mod rustls_backend {
    use std::fs::{self, File};
    use std::io::BufReader;
    use std::path::Path;
    use std::sync::Arc;

    use rustls::crypto::ring::default_provider;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use rustls::version::{TLS12, TLS13};
    use rustls::ServerConfig;

    use super::{compute_cert_fingerprint_sha256, TlsIdentity};
    use crate::receiver::ReceiverError;

    /// Holds an initialized `rustls` server configuration and its exact leaf pin.
    pub struct LoadedTlsServer {
        pub server_config: Arc<ServerConfig>,
        pub identity: TlsIdentity,
    }

    /// Loads PEM certificate chain + private key and builds a TLS 1.3 / TLS 1.2 `ServerConfig`.
    /// Note: TLS 1.2 is explicitly included for Android API 28 (Samsung Galaxy M20) compatibility.
    pub fn load_server_config_from_pem(
        cert_path: &Path,
        key_path: &Path,
    ) -> Result<LoadedTlsServer, ReceiverError> {
        let cert_file = File::open(cert_path).map_err(|e| {
            ReceiverError(format!(
                "Cannot open TLS certificate '{}': {e}",
                cert_path.display()
            ))
        })?;
        let mut cert_reader = BufReader::new(cert_file);
        let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| ReceiverError(format!("Invalid PEM certificate chain: {e}")))?;
        let leaf = certs.first().ok_or_else(|| {
            ReceiverError("TLS certificate PEM file contains no certificates".to_string())
        })?;
        let fingerprint_sha256 = compute_cert_fingerprint_sha256(leaf.as_ref());

        let key_file = File::open(key_path).map_err(|e| {
            ReceiverError(format!(
                "Cannot open TLS private key '{}': {e}",
                key_path.display()
            ))
        })?;
        let mut key_reader = BufReader::new(key_file);
        let key: PrivateKeyDer<'static> = rustls_pemfile::private_key(&mut key_reader)
            .map_err(|e| ReceiverError(format!("Invalid PEM private key: {e}")))?
            .ok_or_else(|| ReceiverError("TLS private key PEM file is empty".to_string()))?;

        let provider = Arc::new(default_provider());
        let server_config = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&TLS13, &TLS12])
            .map_err(|e| ReceiverError(format!("TLS protocol version setup failed: {e}")))?
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(|e| ReceiverError(format!("TLS certificate/key validation failed: {e}")))?;

        Ok(LoadedTlsServer {
            server_config: Arc::new(server_config),
            identity: TlsIdentity {
                fingerprint_sha256,
                cert_path: Some(cert_path.to_path_buf()),
                tls_versions_supported: vec!["TLSv1.3".to_string(), "TLSv1.2".to_string()],
                backend: "rustls-0.23/ring".to_string(),
            },
        })
    }

    /// Ensures a persistent self-signed ECDSA P-256 certificate exists in `cert_dir` and loads it.
    #[cfg(feature = "tls-self-signed")]
    pub fn load_or_generate_self_signed(
        cert_dir: &Path,
        sans: &[String],
    ) -> Result<LoadedTlsServer, ReceiverError> {
        let cert_path = cert_dir.join("desktop_cert.pem");
        let key_path = cert_dir.join("desktop_key.pem");
        if cert_path.is_file() && key_path.is_file() {
            return load_server_config_from_pem(&cert_path, &key_path);
        }
        rotate_self_signed(cert_dir, sans)
    }

    /// Generates a brand-new ECDSA P-256 certificate/key pair atomically (used for initial setup
    /// and explicit operator-initiated certificate rotation).
    #[cfg(feature = "tls-self-signed")]
    pub fn rotate_self_signed(
        cert_dir: &Path,
        sans: &[String],
    ) -> Result<LoadedTlsServer, ReceiverError> {
        fs::create_dir_all(cert_dir).map_err(|e| {
            ReceiverError(format!(
                "Cannot create TLS cert dir '{}': {e}",
                cert_dir.display()
            ))
        })?;
        let mut subject_alt_names = if sans.is_empty() {
            vec!["localhost".to_string(), "127.0.0.1".to_string()]
        } else {
            sans.to_vec()
        };
        if !subject_alt_names.iter().any(|s| s == "localhost") {
            subject_alt_names.push("localhost".to_string());
        }
        let certified = rcgen::generate_simple_self_signed(subject_alt_names)
            .map_err(|e| ReceiverError(format!("Self-signed cert generation failed: {e}")))?;

        let cert_pem = certified.cert.pem();
        let key_pem = certified.key_pair.serialize_pem();
        let cert_path = cert_dir.join("desktop_cert.pem");
        let key_path = cert_dir.join("desktop_key.pem");

        // Write private key FIRST with restrictive 0600 permissions and a unique
        // create_new(true) temp file BEFORE secret bytes hit disk (prevents TOCTOU & symlink clobber).
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let nonce = crate::crypto::generate_token_hex(8);
            let tmp_key = cert_dir.join(format!(".desktop_key.{}.{}.tmp", std::process::id(), &nonce[..16]));
            {
                let mut f = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&tmp_key)
                    .map_err(|e| ReceiverError(format!("Failed creating TLS key temp file: {e}")))?;
                f.write_all(key_pem.as_bytes())
                    .map_err(|e| ReceiverError(format!("Failed writing TLS key: {e}")))?;
                f.sync_all()
                    .map_err(|e| ReceiverError(format!("Failed syncing TLS key: {e}")))?;
            }
            fs::set_permissions(&tmp_key, fs::Permissions::from_mode(0o600)).map_err(|e| {
                let _ = fs::remove_file(&tmp_key);
                ReceiverError(format!("Failed restricting TLS key permissions to 0600: {e}"))
            })?;
            fs::rename(&tmp_key, &key_path).map_err(|e| {
                let _ = fs::remove_file(&tmp_key);
                ReceiverError(format!("Failed finalizing TLS key: {e}"))
            })?;
        }
        #[cfg(not(unix))]
        {
            scancad_project_store::write_atomic(&key_path, key_pem.as_bytes())
                .map_err(|e| ReceiverError(format!("Failed writing TLS key: {e}")))?;
        }

        scancad_project_store::write_atomic(&cert_path, cert_pem.as_bytes())
            .map_err(|e| ReceiverError(format!("Failed writing TLS cert: {e}")))?;

        load_server_config_from_pem(&cert_path, &key_path)
    }

    /// Builds a strict leaf-certificate-pinning `rustls::ClientConfig` matching Android's
    /// `X509TrustManager` SHA-256 leaf verifier for native Rust HTTPS integration tests.
    pub fn build_pinned_client_config(
        expected_pin_sha256_hex: &str,
    ) -> Result<Arc<rustls::ClientConfig>, ReceiverError> {
        use rustls::client::danger::{
            HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
        };
        use rustls::pki_types::{ServerName, UnixTime};
        use rustls::{DigitallySignedStruct, Error as TlsError, SignatureScheme};

        let expected = expected_pin_sha256_hex.trim().to_ascii_lowercase();
        if !super::is_valid_sha256_pin(&expected) {
            return Err(ReceiverError(
                "Invalid expected TLS pin (must be 64 hex chars)".to_string(),
            ));
        }

        #[derive(Debug)]
        struct LeafPinVerifier {
            expected_hex: String,
            provider: Arc<rustls::crypto::CryptoProvider>,
        }

        impl ServerCertVerifier for LeafPinVerifier {
            fn verify_server_cert(
                &self,
                end_entity: &CertificateDer<'_>,
                _intermediates: &[CertificateDer<'_>],
                _server_name: &ServerName<'_>,
                _ocsp_response: &[u8],
                _now: UnixTime,
            ) -> Result<ServerCertVerified, TlsError> {
                let actual = compute_cert_fingerprint_sha256(end_entity.as_ref());
                if crate::crypto::constant_time_eq(actual.as_bytes(), self.expected_hex.as_bytes())
                {
                    Ok(ServerCertVerified::assertion())
                } else {
                    Err(TlsError::General(
                        "Desktop TLS certificate SHA-256 pin mismatch".to_string(),
                    ))
                }
            }

            fn verify_tls12_signature(
                &self,
                message: &[u8],
                cert: &CertificateDer<'_>,
                dss: &DigitallySignedStruct,
            ) -> Result<HandshakeSignatureValid, TlsError> {
                rustls::crypto::verify_tls12_signature(
                    message,
                    cert,
                    dss,
                    &self.provider.signature_verification_algorithms,
                )
            }

            fn verify_tls13_signature(
                &self,
                message: &[u8],
                cert: &CertificateDer<'_>,
                dss: &DigitallySignedStruct,
            ) -> Result<HandshakeSignatureValid, TlsError> {
                rustls::crypto::verify_tls13_signature(
                    message,
                    cert,
                    dss,
                    &self.provider.signature_verification_algorithms,
                )
            }

            fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
                self.provider
                    .signature_verification_algorithms
                    .supported_schemes()
            }
        }

        let provider = Arc::new(default_provider());
        let verifier = Arc::new(LeafPinVerifier {
            expected_hex: expected,
            provider: Arc::clone(&provider),
        });
        let cfg = rustls::ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&TLS13, &TLS12])
            .map_err(|e| ReceiverError(format!("Client TLS version setup failed: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_no_client_auth();
        Ok(Arc::new(cfg))
    }
}
