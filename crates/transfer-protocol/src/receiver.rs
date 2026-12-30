//! Bounded, zero-dependency local-LAN HTTP receiver and client for **scanCAD Desktop**.
//!
//! Security defaults:
//! - Disabled by default; caller must explicitly call `LocalReceiver::start`.
//! - Pairing requests are queued as pending and ALWAYS require explicit desktop approval.
//! - Revoked devices are immediately rejected on every transfer request.
//! - Files are written atomically using `scancad_project_store::write_atomic` with collision
//!   suffixes so originals are never overwritten.
//! - Clean shutdown sets an atomic stop flag and joins the listener thread with bounded polling.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use scancad_capture::sha256_hex;
use scancad_project_store::write_atomic;

use crate::crypto::{
    constant_time_eq, generate_pairing_code, generate_token_hex, unix_timestamp_secs,
};
use crate::package::{extract_capture_package_verified, PACKAGE_EXTENSION};
use crate::protocol::{
    build_signed_headers, json_esc, percent_decode, percent_encode, sanitize_filename,
    unique_non_colliding_path, verify_signed_request, AuthHeaders, ImageTransferMeta, NonceCache,
    PairingDecision, PairingOffer, PairingRequest, SignedRequestInput, TrustedDevice,
    MAX_IMAGE_TRANSFER_BYTES, MAX_PACKAGE_TRANSFER_BYTES, MAX_REQUEST_BODY_BYTES, PROTOCOL_VERSION,
};
use crate::tls::{is_valid_sha256_pin, TlsMode};

#[derive(Debug, Clone)]
pub struct ReceiverConfig {
    pub bind_addr: String,
    pub desktop_id: String,
    pub desktop_name: String,
    pub inbox_dir: PathBuf,
    pub pairing_ttl_secs: u64,
    pub tls_fingerprint_sha256: String,
    /// When `true` (default), refuses binding non-loopback LAN addresses unless TLS is configured.
    /// Prevents plaintext exposure while Android enforces `usesCleartextTraffic="false"`.
    pub require_tls_for_lan: bool,
    /// Set to `true` ONLY when this listener sits behind a real TLS terminator (`rustls`/OS TLS)
    /// whose leaf certificate SHA-256 matches `tls_fingerprint_sha256`.
    pub tls_terminator_configured: bool,
    /// Built-in or external TLS configuration. Defaults to `TlsMode::DisabledLoopbackOnly`,
    /// which allows `127.0.0.1`/`::1` ONLY and refuses non-loopback LAN binds fail-closed.
    pub tls_mode: TlsMode,
}

impl Default for ReceiverConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:0".to_string(),
            desktop_id: format!("desktop-{}", &generate_token_hex(8)[..12]),
            desktop_name: "scanCAD Desktop".to_string(),
            inbox_dir: std::env::temp_dir().join("scancad_mobile_inbox"),
            pairing_ttl_secs: 300,
            tls_fingerprint_sha256: String::new(),
            require_tls_for_lan: true,
            tls_terminator_configured: false,
            tls_mode: TlsMode::DisabledLoopbackOnly,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingPairEntry {
    pub request: PairingRequest,
    pub received_at_unix: u64,
}

#[derive(Debug, Clone)]
pub struct ReceivedTransfer {
    pub transfer_id: String,
    pub device_id: String,
    pub kind: String,
    pub piece_name: String,
    pub piece_kind: String,
    pub saved_path: PathBuf,
    pub sha256: String,
    pub byte_len: u64,
    pub calibration_status: String,
    pub received_at_unix: u64,
    pub extracted_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverError(pub String);

impl std::fmt::Display for ReceiverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReceiverError {}

struct SharedState {
    config: ReceiverConfig,
    bound_addr: String,
    active_offer: PairingOffer,
    pending_pairs: BTreeMap<String, PendingPairEntry>,
    trusted_devices: BTreeMap<String, TrustedDevice>,
    decisions: BTreeMap<String, PairingDecision>,
    decision_pickup_codes: BTreeMap<String, String>,
    failed_pickup_attempts: BTreeMap<String, u32>,
    failed_pair_attempts: u32,
    nonce_cache: NonceCache,
    transfers: Vec<ReceivedTransfer>,
    transfer_seq: u64,
}

/// Thread-safe local receiver controller managed by scanCAD Desktop.
pub struct LocalReceiver {
    state: Arc<Mutex<SharedState>>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl LocalReceiver {
    /// Starts listening on `config.bind_addr`. Caller must explicitly invoke this (never auto-started).
    /// Fails closed on non-loopback LAN binds unless TLS termination (`rustls` or verified external
    /// terminator) + a valid 64-hex leaf certificate SHA-256 pin are configured.
    pub fn start(mut config: ReceiverConfig) -> Result<Self, ReceiverError> {
        let parsed_ip = config
            .bind_addr
            .parse::<std::net::SocketAddr>()
            .map(|sa| sa.ip())
            .ok();
        let is_loopback = parsed_ip.is_some_and(|ip| ip.is_loopback());

        // Resolve optional built-in rustls ServerConfig BEFORE binding the socket.
        #[cfg(feature = "tls-rustls")]
        let rustls_config: Option<Arc<rustls::ServerConfig>> = match &config.tls_mode {
            TlsMode::RustlsPem { cert_path, key_path } => {
                let loaded =
                    crate::tls::rustls_backend::load_server_config_from_pem(cert_path, key_path)?;
                config.tls_fingerprint_sha256 = loaded.identity.fingerprint_sha256;
                config.tls_terminator_configured = true;
                Some(loaded.server_config)
            }
            TlsMode::RustlsSelfSigned {
                cert_dir,
                dns_and_ip_sans,
            } => {
                #[cfg(feature = "tls-self-signed")]
                {
                    let loaded = crate::tls::rustls_backend::load_or_generate_self_signed(
                        cert_dir,
                        dns_and_ip_sans,
                    )?;
                    config.tls_fingerprint_sha256 = loaded.identity.fingerprint_sha256;
                    config.tls_terminator_configured = true;
                    Some(loaded.server_config)
                }
                #[cfg(not(feature = "tls-self-signed"))]
                {
                    let _ = (cert_dir, dns_and_ip_sans);
                    return Err(ReceiverError(
                        "TlsMode::RustlsSelfSigned requires compiling with --features tls-self-signed"
                            .to_string(),
                    ));
                }
            }
            TlsMode::ExternalTerminator { fingerprint_sha256 } => {
                if !is_valid_sha256_pin(fingerprint_sha256) {
                    return Err(ReceiverError(
                        "ExternalTerminator requires a valid 64-hex SHA-256 fingerprint"
                            .to_string(),
                    ));
                }
                config.tls_fingerprint_sha256 = fingerprint_sha256.trim().to_ascii_lowercase();
                config.tls_terminator_configured = true;
                None
            }
            TlsMode::DisabledLoopbackOnly => None,
        };

        #[cfg(not(feature = "tls-rustls"))]
        match &config.tls_mode {
            TlsMode::RustlsPem { .. } => {
                return Err(ReceiverError(
                    "TlsMode::RustlsPem requires compiling scancad-transfer-protocol with --features tls-rustls (refusing plaintext fallback)."
                        .to_string(),
                ));
            }
            TlsMode::RustlsSelfSigned { .. } => {
                return Err(ReceiverError(
                    "TlsMode::RustlsSelfSigned requires compiling scancad-transfer-protocol with --features tls-self-signed (refusing plaintext fallback)."
                        .to_string(),
                ));
            }
            TlsMode::ExternalTerminator { fingerprint_sha256 } => {
                if !is_valid_sha256_pin(fingerprint_sha256) {
                    return Err(ReceiverError(
                        "ExternalTerminator requires a valid 64-hex SHA-256 fingerprint"
                            .to_string(),
                    ));
                }
                config.tls_fingerprint_sha256 = fingerprint_sha256.trim().to_ascii_lowercase();
                config.tls_terminator_configured = true;
            }
            TlsMode::DisabledLoopbackOnly => {}
        }

        if !is_loopback && config.require_tls_for_lan {
            let valid_pin = is_valid_sha256_pin(&config.tls_fingerprint_sha256);
            if !config.tls_terminator_configured || !valid_pin {
                return Err(ReceiverError(
                    "Refusing unencrypted LAN bind: configure TLS termination and a 64-hex tls_fingerprint_sha256 (Android enforces usesCleartextTraffic=false). Use 127.0.0.1 for local loopback testing.".to_string(),
                ));
            }
        }
        fs::create_dir_all(&config.inbox_dir)
            .map_err(|e| ReceiverError(format!("Cannot create inbox dir: {e}")))?;
        let listener = TcpListener::bind(&config.bind_addr)
            .map_err(|e| ReceiverError(format!("Cannot bind '{}': {e}", config.bind_addr)))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| ReceiverError(format!("Cannot configure nonblocking socket: {e}")))?;
        let actual_addr = listener
            .local_addr()
            .map_err(|e| ReceiverError(format!("Cannot read bound address: {e}")))?;
        let host = if actual_addr.ip().is_unspecified() {
            "127.0.0.1".to_string()
        } else {
            actual_addr.ip().to_string()
        };
        let offer = PairingOffer {
            protocol_version: PROTOCOL_VERSION.to_string(),
            desktop_id: config.desktop_id.clone(),
            desktop_name: config.desktop_name.clone(),
            host,
            port: actual_addr.port(),
            pairing_code: generate_pairing_code(),
            tls_fingerprint_sha256: config.tls_fingerprint_sha256.clone(),
            expires_at_unix: unix_timestamp_secs() + config.pairing_ttl_secs,
        };

        let state = Arc::new(Mutex::new(SharedState {
            config,
            bound_addr: actual_addr.to_string(),
            active_offer: offer,
            pending_pairs: BTreeMap::new(),
            trusted_devices: BTreeMap::new(),
            decisions: BTreeMap::new(),
            decision_pickup_codes: BTreeMap::new(),
            failed_pickup_attempts: BTreeMap::new(),
            failed_pair_attempts: 0,
            nonce_cache: NonceCache::new(),
            transfers: Vec::new(),
            transfer_seq: 1,
        }));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let st_clone = Arc::clone(&state);
        let flag_clone = Arc::clone(&stop_flag);

        #[cfg(feature = "tls-rustls")]
        let worker = thread::Builder::new()
            .name("scancad-mobile-rx".to_string())
            .spawn(move || accept_loop(listener, st_clone, flag_clone, rustls_config))
            .map_err(|e| ReceiverError(format!("Cannot spawn receiver thread: {e}")))?;

        #[cfg(not(feature = "tls-rustls"))]
        let worker = thread::Builder::new()
            .name("scancad-mobile-rx".to_string())
            .spawn(move || accept_loop(listener, st_clone, flag_clone))
            .map_err(|e| ReceiverError(format!("Cannot spawn receiver thread: {e}")))?;

        Ok(Self {
            state,
            stop_flag,
            worker: Some(worker),
        })
    }

    pub fn is_tls_active(&self) -> bool {
        self.state
            .lock()
            .map(|s| s.config.tls_terminator_configured)
            .unwrap_or(false)
    }

    pub fn active_tls_fingerprint(&self) -> String {
        self.state
            .lock()
            .map(|s| s.config.tls_fingerprint_sha256.clone())
            .unwrap_or_default()
    }

    pub fn bound_addr(&self) -> String {
        self.state.lock().map(|s| s.bound_addr.clone()).unwrap_or_default()
    }

    pub fn current_offer(&self) -> PairingOffer {
        self.state
            .lock()
            .expect("receiver lock")
            .active_offer
            .clone()
    }

    pub fn rotate_pairing_code(&self) -> PairingOffer {
        let mut s = self.state.lock().expect("receiver lock");
        s.active_offer.pairing_code = generate_pairing_code();
        s.active_offer.expires_at_unix = unix_timestamp_secs() + s.config.pairing_ttl_secs;
        s.active_offer.clone()
    }

    pub fn pending_pairs(&self) -> Vec<PendingPairEntry> {
        self.state
            .lock()
            .expect("receiver lock")
            .pending_pairs
            .values()
            .cloned()
            .collect()
    }

    pub fn trusted_devices(&self) -> Vec<TrustedDevice> {
        self.state
            .lock()
            .expect("receiver lock")
            .trusted_devices
            .values()
            .cloned()
            .collect()
    }

    pub fn received_transfers(&self) -> Vec<ReceivedTransfer> {
        self.state
            .lock()
            .expect("receiver lock")
            .transfers
            .clone()
    }

    /// Explicitly approves a pending phone pairing request, issuing a fresh 256-bit secret.
    pub fn approve_device(&self, device_id: &str) -> Result<TrustedDevice, ReceiverError> {
        let mut s = self.state.lock().expect("receiver lock");
        let entry = s
            .pending_pairs
            .remove(device_id)
            .ok_or_else(|| ReceiverError(format!("No pending pairing for '{device_id}'")))?;
        let now = unix_timestamp_secs();
        let secret = generate_token_hex(32);
        let dev = TrustedDevice {
            device_id: entry.request.device_id.clone(),
            device_name: entry.request.device_name,
            model: entry.request.model,
            shared_secret_hex: secret.clone(),
            paired_at_unix: now,
            last_seen_unix: now,
            revoked: false,
        };
        let decision = PairingDecision {
            approved: true,
            device_id: dev.device_id.clone(),
            shared_secret_hex: Some(secret),
            desktop_id: s.config.desktop_id.clone(),
            desktop_name: s.config.desktop_name.clone(),
            tls_fingerprint_sha256: s.config.tls_fingerprint_sha256.clone(),
            reason: "Approved by desktop operator".to_string(),
        };
        s.trusted_devices.insert(dev.device_id.clone(), dev.clone());
        s.decision_pickup_codes
            .insert(dev.device_id.clone(), entry.request.pairing_code);
        s.decisions.insert(dev.device_id.clone(), decision);
        Ok(dev)
    }

    /// Explicitly denies a pending phone pairing request.
    pub fn deny_device(&self, device_id: &str, reason: &str) -> Result<(), ReceiverError> {
        let mut s = self.state.lock().expect("receiver lock");
        let entry = s
            .pending_pairs
            .remove(device_id)
            .ok_or_else(|| ReceiverError(format!("No pending pairing for '{device_id}'")))?;
        let decision = PairingDecision {
            approved: false,
            device_id: device_id.to_string(),
            shared_secret_hex: None,
            desktop_id: s.config.desktop_id.clone(),
            desktop_name: s.config.desktop_name.clone(),
            tls_fingerprint_sha256: s.config.tls_fingerprint_sha256.clone(),
            reason: reason.to_string(),
        };
        s.decision_pickup_codes
            .insert(device_id.to_string(), entry.request.pairing_code);
        s.decisions.insert(device_id.to_string(), decision);
        Ok(())
    }

    /// Revokes a previously trusted device so all subsequent requests fail immediately.
    pub fn revoke_device(&self, device_id: &str) -> Result<(), ReceiverError> {
        let mut s = self.state.lock().expect("receiver lock");
        let dev = s
            .trusted_devices
            .get_mut(device_id)
            .ok_or_else(|| ReceiverError(format!("Unknown device '{device_id}'")))?;
        dev.revoked = true;
        Ok(())
    }

    /// Stops the receiver cleanly without hanging.
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for LocalReceiver {
    fn drop(&mut self) {
        self.stop();
    }
}

const MAX_CONCURRENT_CONNECTIONS: usize = 16;
const MAX_HEADER_LINE_BYTES: usize = 8192;
const MAX_HEADER_COUNT: usize = 64;

struct ActiveConnGuard(Arc<AtomicUsize>);
impl Drop for ActiveConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(feature = "tls-rustls")]
fn accept_loop(
    listener: TcpListener,
    state: Arc<Mutex<SharedState>>,
    stop_flag: Arc<AtomicBool>,
    tls_config: Option<Arc<rustls::ServerConfig>>,
) {
    let active = Arc::new(AtomicUsize::new(0));
    while !stop_flag.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                if active.fetch_add(1, Ordering::AcqRel) >= MAX_CONCURRENT_CONNECTIONS {
                    active.fetch_sub(1, Ordering::AcqRel);
                    drop(stream);
                    continue;
                }
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
                let st = Arc::clone(&state);
                let tls_opt = tls_config.clone();
                let guard = ActiveConnGuard(Arc::clone(&active));
                let _ = thread::Builder::new()
                    .name("scancad-mobile-conn".to_string())
                    .spawn(move || {
                        let _g = guard;
                        if let Some(cfg) = tls_opt {
                            if let Ok(conn) = rustls::ServerConnection::new(cfg) {
                                let tls_stream = rustls::StreamOwned::new(conn, stream);
                                let _ = handle_stream(tls_stream, &st);
                            }
                        } else {
                            let _ = handle_stream(stream, &st);
                        }
                    });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

#[cfg(not(feature = "tls-rustls"))]
fn accept_loop(listener: TcpListener, state: Arc<Mutex<SharedState>>, stop_flag: Arc<AtomicBool>) {
    let active = Arc::new(AtomicUsize::new(0));
    while !stop_flag.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                if active.fetch_add(1, Ordering::AcqRel) >= MAX_CONCURRENT_CONNECTIONS {
                    active.fetch_sub(1, Ordering::AcqRel);
                    drop(stream);
                    continue;
                }
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
                let st = Arc::clone(&state);
                let guard = ActiveConnGuard(Arc::clone(&active));
                let _ = thread::Builder::new()
                    .name("scancad-mobile-conn".to_string())
                    .spawn(move || {
                        let _g = guard;
                        let _ = handle_stream(stream, &st);
                    });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// Reads a single HTTP line bounded to `max_bytes` so slow/oversized header attacks cannot OOM.
fn read_line_bounded<R: BufRead>(reader: &mut R, max_bytes: usize) -> std::io::Result<Option<String>> {
    let mut buf = Vec::new();
    let mut total = 0usize;
    loop {
        let avail = reader.fill_buf()?;
        if avail.is_empty() {
            break;
        }
        if let Some(pos) = avail.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if total + take > max_bytes {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Line too long"));
            }
            buf.extend_from_slice(&avail[..take]);
            reader.consume(take);
            break;
        }
        let take = avail.len();
        if total + take > max_bytes {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Line too long"));
        }
        buf.extend_from_slice(avail);
        reader.consume(take);
        total += take;
    }
    if buf.is_empty() {
        return Ok(None);
    }
    String::from_utf8(buf)
        .map(Some)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Non-UTF-8 header line"))
}

fn write_response<W: Write>(stream: &mut W, status: u16, reason: &str, json_body: &str) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json_body}",
        json_body.len()
    );
    stream.write_all(resp.as_bytes())?;
    stream.flush()
}

fn parse_auth_headers(headers: &BTreeMap<String, String>) -> Result<AuthHeaders, String> {
    Ok(AuthHeaders {
        protocol_version: headers
            .get("x-scancad-version")
            .cloned()
            .unwrap_or_default(),
        device_id: headers
            .get("x-scancad-device")
            .cloned()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Missing X-ScanCAD-Device header".to_string())?,
        timestamp_unix: headers
            .get("x-scancad-timestamp")
            .ok_or_else(|| "Missing X-ScanCAD-Timestamp header".to_string())?
            .parse()
            .map_err(|_| "Invalid X-ScanCAD-Timestamp header".to_string())?,
        nonce: headers
            .get("x-scancad-nonce")
            .cloned()
            .unwrap_or_default(),
        body_sha256: headers
            .get("x-scancad-body-sha256")
            .cloned()
            .unwrap_or_default(),
        signature_hex: headers
            .get("x-scancad-signature")
            .cloned()
            .unwrap_or_default(),
    })
}

fn handle_stream<S: Read + Write>(stream: S, state: &Arc<Mutex<SharedState>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let request_line = match read_line_bounded(&mut reader, MAX_HEADER_LINE_BYTES) {
        Ok(Some(l)) => l,
        Ok(None) => return Ok(()),
        Err(_) => {
            return write_response(
                reader.get_mut(),
                414,
                "URI Too Long",
                "{\"error\":\"Request line exceeds maximum length or is invalid UTF-8\"}",
            );
        }
    };
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() != 3 || !matches!(parts[2], "HTTP/1.0" | "HTTP/1.1") {
        return write_response(reader.get_mut(), 400, "Bad Request", "{\"error\":\"Malformed request line\"}");
    }
    let method = parts[0].to_ascii_uppercase();
    let full_path = parts[1];
    let (path, query) = full_path.split_once('?').unwrap_or((full_path, ""));

    let mut headers = BTreeMap::new();
    let mut header_count = 0usize;
    loop {
        let line = match read_line_bounded(&mut reader, MAX_HEADER_LINE_BYTES) {
            Ok(Some(l)) => l,
            Ok(None) => return Ok(()),
            Err(_) => {
                return write_response(
                    reader.get_mut(),
                    431,
                    "Request Header Fields Too Large",
                    "{\"error\":\"Header line exceeds maximum length\"}",
                );
            }
        };
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        header_count += 1;
        if header_count > MAX_HEADER_COUNT {
            return write_response(
                reader.get_mut(),
                431,
                "Request Header Fields Too Large",
                "{\"error\":\"Too many HTTP headers\"}",
            );
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.is_empty() || k.bytes().any(|b| b <= 0x20 || b >= 0x7f) {
                return write_response(
                    reader.get_mut(),
                    400,
                    "Bad Request",
                    "{\"error\":\"Invalid HTTP header name\"}",
                );
            }
            let key = k.to_ascii_lowercase();
            let val = v.trim().to_string();
            let is_sensitive = key == "content-length"
                || key == "transfer-encoding"
                || key.starts_with("x-scancad-");
            if is_sensitive && headers.contains_key(&key) {
                return write_response(
                    reader.get_mut(),
                    400,
                    "Bad Request",
                    "{\"error\":\"Duplicate sensitive HTTP header rejected\"}",
                );
            }
            headers.insert(key, val);
        } else {
            return write_response(
                reader.get_mut(),
                400,
                "Bad Request",
                "{\"error\":\"Malformed HTTP header line\"}",
            );
        }
    }

    // Reject any Transfer-Encoding header explicitly to eliminate smuggling ambiguities.
    if headers.contains_key("transfer-encoding") {
        return write_response(
            reader.get_mut(),
            501,
            "Not Implemented",
            "{\"error\":\"Transfer-Encoding is not supported; send Content-Length\"}",
        );
    }

    const MAX_PAIR_REQUEST_BYTES: usize = 16 * 1024;
    let route_cap = match (method.as_str(), path) {
        ("GET", _) => 0usize,
        ("POST", "/v1/pair/request") => MAX_PAIR_REQUEST_BYTES,
        ("POST", "/v1/transfer/image") => MAX_IMAGE_TRANSFER_BYTES,
        ("POST", "/v1/transfer/package") => MAX_PACKAGE_TRANSFER_BYTES,
        _ => 0usize,
    };

    let content_len: usize = match headers.get("content-length") {
        Some(v) => match v.parse::<usize>() {
            Ok(n) if n <= route_cap && n <= MAX_REQUEST_BODY_BYTES => n,
            Ok(_) => {
                return write_response(
                    reader.get_mut(),
                    413,
                    "Payload Too Large",
                    "{\"error\":\"Payload exceeds route size limit\"}",
                );
            }
            Err(_) => {
                return write_response(
                    reader.get_mut(),
                    400,
                    "Bad Request",
                    "{\"error\":\"Invalid Content-Length\"}",
                );
            }
        },
        None => 0,
    };

    // Fail closed BEFORE allocating multi-megabyte upload buffers for unauthorized/revoked callers.
    if matches!((method.as_str(), path), ("POST", "/v1/transfer/image" | "/v1/transfer/package")) {
        let auth_preview = match parse_auth_headers(&headers) {
            Ok(a) => a,
            Err(e) => {
                return write_response(
                    reader.get_mut(),
                    401,
                    "Unauthorized",
                    &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                );
            }
        };
        let s = state.lock().expect("receiver lock");
        match s.trusted_devices.get(&auth_preview.device_id) {
            Some(d) if !d.revoked => {}
            Some(_) => {
                return write_response(
                    reader.get_mut(),
                    403,
                    "Forbidden",
                    "{\"error\":\"Device has been revoked\"}",
                );
            }
            None => {
                return write_response(
                    reader.get_mut(),
                    401,
                    "Unauthorized",
                    "{\"error\":\"Device is not paired\"}",
                );
            }
        }
    }

    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body)?;
    }

    match (method.as_str(), path) {
        ("GET", "/v1/status") => {
            let s = state.lock().expect("receiver lock");
            let json = format!(
                "{{\"protocol_version\":\"{}\",\"desktop_id\":\"{}\",\"desktop_name\":\"{}\",\"requires_approval\":true,\"tls_configured\":{}}}",
                json_esc(PROTOCOL_VERSION),
                json_esc(&s.config.desktop_id),
                json_esc(&s.config.desktop_name),
                s.config.tls_terminator_configured,
            );
            write_response(reader.get_mut(), 200, "OK", &json)
        }
        ("POST", "/v1/pair/request") => {
            let Ok(raw) = std::str::from_utf8(&body) else {
                return write_response(reader.get_mut(), 400, "Bad Request", "{\"error\":\"Invalid UTF-8\"}");
            };
            let req = match PairingRequest::from_json(raw) {
                Ok(r) => r,
                Err(e) => {
                    return write_response(
                        reader.get_mut(),
                        400,
                        "Bad Request",
                        &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                    );
                }
            };
            let mut s = state.lock().expect("receiver lock");
            let now = unix_timestamp_secs();
            if now > s.active_offer.expires_at_unix {
                return write_response(
                    reader.get_mut(),
                    403,
                    "Forbidden",
                    "{\"error\":\"Pairing code expired; rotate code on desktop\"}",
                );
            }
            if !constant_time_eq(
                req.pairing_code.as_bytes(),
                s.active_offer.pairing_code.as_bytes(),
            ) {
                s.failed_pair_attempts = s.failed_pair_attempts.saturating_add(1);
                if s.failed_pair_attempts >= 5 {
                    s.failed_pair_attempts = 0;
                    s.active_offer.pairing_code = generate_pairing_code();
                    s.active_offer.expires_at_unix = now + s.config.pairing_ttl_secs;
                    return write_response(
                        reader.get_mut(),
                        429,
                        "Too Many Requests",
                        "{\"error\":\"Too many invalid pairing attempts; code rotated on desktop\"}",
                    );
                }
                return write_response(
                    reader.get_mut(),
                    403,
                    "Forbidden",
                    "{\"error\":\"Invalid pairing code\"}",
                );
            }
            s.failed_pair_attempts = 0;
            let dev_id = req.device_id.clone();
            s.decisions.remove(&dev_id);
            s.decision_pickup_codes.remove(&dev_id);
            s.pending_pairs.insert(
                dev_id,
                PendingPairEntry {
                    request: req,
                    received_at_unix: now,
                },
            );
            write_response(
                reader.get_mut(),
                202,
                "Accepted",
                "{\"status\":\"pending_desktop_approval\"}",
            )
        }
        ("GET", "/v1/pair/status") => {
            let device_id = query_param(query, "device_id").unwrap_or_default();
            let provided_code = headers
                .get("x-scancad-pair-code")
                .map(String::as_str)
                .unwrap_or("");
            let mut s = state.lock().expect("receiver lock");
            if s.decisions.contains_key(&device_id) {
                let expected = s
                    .decision_pickup_codes
                    .get(&device_id)
                    .map(String::as_str)
                    .unwrap_or("");
                if expected.is_empty() || !constant_time_eq(provided_code.as_bytes(), expected.as_bytes()) {
                    let attempts = s.failed_pickup_attempts.entry(device_id.clone()).or_insert(0);
                    *attempts = attempts.saturating_add(1);
                    if *attempts >= 5 {
                        s.decisions.remove(&device_id);
                        s.decision_pickup_codes.remove(&device_id);
                        s.failed_pickup_attempts.remove(&device_id);
                        return write_response(
                            reader.get_mut(),
                            429,
                            "Too Many Requests",
                            "{\"error\":\"Too many invalid pickup code attempts; decision purged\"}",
                        );
                    }
                    return write_response(
                        reader.get_mut(),
                        403,
                        "Forbidden",
                        "{\"error\":\"Valid X-ScanCAD-Pair-Code required to retrieve pairing decision\"}",
                    );
                }
                s.failed_pickup_attempts.remove(&device_id);
                let decision = s.decisions.remove(&device_id).expect("checked");
                s.decision_pickup_codes.remove(&device_id);
                write_response(reader.get_mut(), 200, "OK", &decision.to_json())
            } else if s.pending_pairs.contains_key(&device_id) {
                write_response(reader.get_mut(), 202, "Accepted", "{\"status\":\"pending\"}")
            } else {
                write_response(reader.get_mut(), 404, "Not Found", "{\"error\":\"Unknown device\"}")
            }
        }
        ("POST", "/v1/transfer/image") => {
            if body.len() > MAX_IMAGE_TRANSFER_BYTES {
                return write_response(
                    reader.get_mut(),
                    413,
                    "Payload Too Large",
                    "{\"error\":\"Image exceeds 64 MiB limit\"}",
                );
            }
            let auth = match parse_auth_headers(&headers) {
                Ok(a) => a,
                Err(e) => {
                    return write_response(
                        reader.get_mut(),
                        401,
                        "Unauthorized",
                        &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                    );
                }
            };
            let now = unix_timestamp_secs();
            let mut s = state.lock().expect("receiver lock");
            let secret = match s.trusted_devices.get(&auth.device_id) {
                Some(d) if !d.revoked => d.shared_secret_hex.clone(),
                Some(_) => {
                    return write_response(
                        reader.get_mut(),
                        403,
                        "Forbidden",
                        "{\"error\":\"Device has been revoked\"}",
                    );
                }
                None => {
                    return write_response(
                        reader.get_mut(),
                        401,
                        "Unauthorized",
                        "{\"error\":\"Device is not paired\"}",
                    );
                }
            };
            if let Err(e) = verify_signed_request(&auth, &secret, "POST", path, &body, now, &mut s.nonce_cache) {
                return write_response(
                    reader.get_mut(),
                    401,
                    "Unauthorized",
                    &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                );
            }
            let meta_raw = match headers.get("x-scancad-meta").map(|s| percent_decode(s)) {
                Some(Ok(v)) => v,
                _ => {
                    return write_response(
                        reader.get_mut(),
                        400,
                        "Bad Request",
                        "{\"error\":\"Missing or invalid X-ScanCAD-Meta header\"}",
                    );
                }
            };
            let meta = match ImageTransferMeta::from_json(&meta_raw) {
                Ok(m) => m,
                Err(e) => {
                    return write_response(
                        reader.get_mut(),
                        400,
                        "Bad Request",
                        &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                    );
                }
            };
            let actual_sha = sha256_hex(&body);
            if !constant_time_eq(actual_sha.as_bytes(), meta.sha256.as_bytes()) {
                return write_response(
                    reader.get_mut(),
                    422,
                    "Unprocessable Entity",
                    "{\"error\":\"Uploaded image SHA-256 mismatch\"}",
                );
            }
            if let Some(d) = s.trusted_devices.get_mut(&auth.device_id) {
                d.last_seen_unix = now;
            }
            let safe_proj = sanitize_filename(&meta.project_id).unwrap_or_else(|_| "inbox".to_string());
            let target_dir = s.config.inbox_dir.join(safe_proj);
            fs::create_dir_all(&target_dir)?;
            let out_path = unique_non_colliding_path(&target_dir, &meta.filename);
            write_atomic(&out_path, &body)?;
            let tid = format!("tx-{:04}", s.transfer_seq);
            s.transfer_seq += 1;
            let rec = ReceivedTransfer {
                transfer_id: tid.clone(),
                device_id: auth.device_id,
                kind: "image".to_string(),
                piece_name: meta.piece_name,
                piece_kind: meta.piece_kind,
                saved_path: out_path.clone(),
                sha256: actual_sha.clone(),
                byte_len: body.len() as u64,
                calibration_status: meta.calibration_status,
                received_at_unix: now,
                extracted_paths: vec![out_path],
            };
            s.transfers.push(rec);
            write_response(
                reader.get_mut(),
                200,
                "OK",
                &format!(
                    "{{\"transfer_id\":\"{tid}\",\"sha256\":\"{actual_sha}\",\"status\":\"received\"}}"
                ),
            )
        }
        ("POST", "/v1/transfer/package") => {
            if body.len() > MAX_PACKAGE_TRANSFER_BYTES {
                return write_response(
                    reader.get_mut(),
                    413,
                    "Payload Too Large",
                    "{\"error\":\"Package exceeds 256 MiB limit\"}",
                );
            }
            let auth = match parse_auth_headers(&headers) {
                Ok(a) => a,
                Err(e) => {
                    return write_response(
                        reader.get_mut(),
                        401,
                        "Unauthorized",
                        &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                    );
                }
            };
            let now = unix_timestamp_secs();
            let (inbox_dir, seq) = {
                let mut s = state.lock().expect("receiver lock");
                let secret = match s.trusted_devices.get(&auth.device_id) {
                    Some(d) if !d.revoked => d.shared_secret_hex.clone(),
                    Some(_) => {
                        return write_response(
                            reader.get_mut(),
                            403,
                            "Forbidden",
                            "{\"error\":\"Device has been revoked\"}",
                        );
                    }
                    None => {
                        return write_response(
                            reader.get_mut(),
                            401,
                            "Unauthorized",
                            "{\"error\":\"Device is not paired\"}",
                        );
                    }
                };
                if let Err(e) = verify_signed_request(&auth, &secret, "POST", path, &body, now, &mut s.nonce_cache) {
                    return write_response(
                        reader.get_mut(),
                        401,
                        "Unauthorized",
                        &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                    );
                }
                if let Some(d) = s.trusted_devices.get_mut(&auth.device_id) {
                    d.last_seen_unix = now;
                }
                let seq = s.transfer_seq;
                s.transfer_seq += 1;
                (s.config.inbox_dir.clone(), seq)
            };
            let pkg_path = unique_non_colliding_path(&inbox_dir, &format!("package_{seq}.{PACKAGE_EXTENSION}"));
            write_atomic(&pkg_path, &body)?;
            let extract_dir = inbox_dir.join(format!("package_{seq}"));
            let (manifest, extracted) = match extract_capture_package_verified(&pkg_path, &extract_dir) {
                Ok(v) => v,
                Err(e) => {
                    let _ = fs::remove_file(&pkg_path);
                    return write_response(
                        reader.get_mut(),
                        422,
                        "Unprocessable Entity",
                        &format!("{{\"error\":\"{}\"}}", json_esc(&e)),
                    );
                }
            };
            let pkg_sha = sha256_hex(&body);
            let tid = format!("tx-{seq:04}");
            let mut s = state.lock().expect("receiver lock");
            s.transfers.push(ReceivedTransfer {
                transfer_id: tid.clone(),
                device_id: auth.device_id,
                kind: "package".to_string(),
                piece_name: manifest.project_name.clone(),
                piece_kind: "ProjectPackage".to_string(),
                saved_path: pkg_path,
                sha256: pkg_sha.clone(),
                byte_len: body.len() as u64,
                calibration_status: if manifest
                    .files
                    .iter()
                    .all(|f| f.calibration_status == "MARKERS_DETECTED")
                {
                    "MARKERS_DETECTED".to_string()
                } else {
                    "UNCALIBRATED".to_string()
                },
                received_at_unix: now,
                extracted_paths: extracted,
            });
            write_response(
                reader.get_mut(),
                200,
                "OK",
                &format!(
                    "{{\"transfer_id\":\"{tid}\",\"sha256\":\"{pkg_sha}\",\"files\":{},\"status\":\"received\"}}",
                    manifest.files.len()
                ),
            )
        }
        _ => write_response(reader.get_mut(), 404, "Not Found", "{\"error\":\"Unknown endpoint\"}"),
    }
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return percent_decode(v).ok();
            }
        }
    }
    None
}

/// Pure-Rust HTTP client for local-LAN integration testing and CLI/mobile-core helpers.
#[derive(Debug, Clone)]
pub struct TransferClient {
    pub host_port: String,
}

impl TransferClient {
    pub fn new(host_port: impl Into<String>) -> Self {
        Self {
            host_port: host_port.into(),
        }
    }

    pub fn send_request(
        &self,
        method: &str,
        path: &str,
        extra_headers: &[(&str, String)],
        body: &[u8],
    ) -> Result<(u16, String), ReceiverError> {
        let mut stream = TcpStream::connect(&self.host_port)
            .map_err(|e| ReceiverError(format!("Connect '{}' failed: {e}", self.host_port)))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.host_port,
            body.len()
        );
        for (k, v) in extra_headers {
            if k.contains(['\r', '\n']) || v.contains(['\r', '\n']) {
                return Err(ReceiverError("Invalid CRLF character in HTTP header".to_string()));
            }
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        head.push_str("\r\n");
        stream
            .write_all(head.as_bytes())
            .map_err(|e| ReceiverError(format!("Write headers failed: {e}")))?;
        if !body.is_empty() {
            stream
                .write_all(body)
                .map_err(|e| ReceiverError(format!("Write body failed: {e}")))?;
        }
        stream
            .flush()
            .map_err(|e| ReceiverError(format!("Flush failed: {e}")))?;

        let mut raw = Vec::new();
        stream
            .read_to_end(&mut raw)
            .map_err(|e| ReceiverError(format!("Read response failed: {e}")))?;
        let text = String::from_utf8_lossy(&raw).to_string();
        let (hdr, resp_body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status: u16 = hdr
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        Ok((status, resp_body.to_string()))
    }

    /// Sends a TLS-pinned HTTPS request matching Android's leaf SHA-256 certificate verification.
    #[cfg(feature = "tls-rustls")]
    pub fn send_request_tls_pinned(
        &self,
        server_name: &str,
        expected_pin_sha256_hex: &str,
        method: &str,
        path: &str,
        extra_headers: &[(&str, String)],
        body: &[u8],
    ) -> Result<(u16, String), ReceiverError> {
        let cfg = crate::tls::rustls_backend::build_pinned_client_config(expected_pin_sha256_hex)?;
        let sni = rustls::pki_types::ServerName::try_from(server_name.to_string())
            .map_err(|_| ReceiverError(format!("Invalid TLS server name '{server_name}'")))?;
        let conn = rustls::ClientConnection::new(cfg, sni)
            .map_err(|e| ReceiverError(format!("TLS client init failed: {e}")))?;
        let tcp = TcpStream::connect(&self.host_port)
            .map_err(|e| ReceiverError(format!("Connect '{}' failed: {e}", self.host_port)))?;
        let _ = tcp.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = tcp.set_write_timeout(Some(Duration::from_secs(10)));
        let mut tls = rustls::StreamOwned::new(conn, tcp);

        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.host_port,
            body.len()
        );
        for (k, v) in extra_headers {
            if k.contains(['\r', '\n']) || v.contains(['\r', '\n']) {
                return Err(ReceiverError("Invalid CRLF character in HTTP header".to_string()));
            }
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        head.push_str("\r\n");
        tls.write_all(head.as_bytes())
            .map_err(|e| ReceiverError(format!("TLS write headers failed: {e}")))?;
        if !body.is_empty() {
            tls.write_all(body)
                .map_err(|e| ReceiverError(format!("TLS write body failed: {e}")))?;
        }
        tls.flush()
            .map_err(|e| ReceiverError(format!("TLS flush failed: {e}")))?;

        let mut raw = Vec::new();
        tls.read_to_end(&mut raw)
            .map_err(|e| ReceiverError(format!("TLS read response failed: {e}")))?;
        let text = String::from_utf8_lossy(&raw).to_string();
        let (hdr, resp_body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status: u16 = hdr
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        Ok((status, resp_body.to_string()))
    }

    pub fn request_pairing(&self, req: &PairingRequest) -> Result<(u16, String), ReceiverError> {
        self.send_request(
            "POST",
            "/v1/pair/request",
            &[("Content-Type", "application/json".to_string())],
            req.to_json().as_bytes(),
        )
    }

    pub fn poll_pairing(&self, device_id: &str) -> Result<(u16, String), ReceiverError> {
        self.send_request(
            "GET",
            &format!("/v1/pair/status?device_id={}", percent_encode(device_id)),
            &[],
            &[],
        )
    }

    pub fn poll_pairing_with_code(
        &self,
        device_id: &str,
        pairing_code: &str,
    ) -> Result<(u16, String), ReceiverError> {
        self.send_request(
            "GET",
            &format!("/v1/pair/status?device_id={}", percent_encode(device_id)),
            &[("X-ScanCAD-Pair-Code", pairing_code.to_string())],
            &[],
        )
    }

    pub fn upload_image(
        &self,
        device_id: &str,
        shared_secret_hex: &str,
        meta: &ImageTransferMeta,
        image_bytes: &[u8],
    ) -> Result<(u16, String), ReceiverError> {
        let now = unix_timestamp_secs();
        let nonce = generate_token_hex(12);
        let auth = build_signed_headers(
            device_id,
            shared_secret_hex,
            &SignedRequestInput {
                method: "POST",
                path: "/v1/transfer/image",
                timestamp_unix: now,
                nonce: &nonce,
                body: image_bytes,
            },
        );
        self.send_request(
            "POST",
            "/v1/transfer/image",
            &[
                ("X-ScanCAD-Version", auth.protocol_version),
                ("X-ScanCAD-Device", auth.device_id),
                ("X-ScanCAD-Timestamp", auth.timestamp_unix.to_string()),
                ("X-ScanCAD-Nonce", auth.nonce),
                ("X-ScanCAD-Body-Sha256", auth.body_sha256),
                ("X-ScanCAD-Signature", auth.signature_hex),
                ("X-ScanCAD-Meta", percent_encode(&meta.to_json())),
            ],
            image_bytes,
        )
    }

    pub fn upload_package(
        &self,
        device_id: &str,
        shared_secret_hex: &str,
        package_bytes: &[u8],
    ) -> Result<(u16, String), ReceiverError> {
        let now = unix_timestamp_secs();
        let nonce = generate_token_hex(12);
        let auth = build_signed_headers(
            device_id,
            shared_secret_hex,
            &SignedRequestInput {
                method: "POST",
                path: "/v1/transfer/package",
                timestamp_unix: now,
                nonce: &nonce,
                body: package_bytes,
            },
        );
        self.send_request(
            "POST",
            "/v1/transfer/package",
            &[
                ("X-ScanCAD-Version", auth.protocol_version),
                ("X-ScanCAD-Device", auth.device_id),
                ("X-ScanCAD-Timestamp", auth.timestamp_unix.to_string()),
                ("X-ScanCAD-Nonce", auth.nonce),
                ("X-ScanCAD-Body-Sha256", auth.body_sha256),
                ("X-ScanCAD-Signature", auth.signature_hex),
            ],
            package_bytes,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::{build_capture_package, CapturePackageFile};

    fn tmp_inbox(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("scancad_rx_{tag}_{nanos}_{}", std::process::id()))
    }

    #[test]
    fn full_pairing_upload_collision_and_revocation_flow() {
        let inbox = tmp_inbox("flow");
        let cfg = ReceiverConfig {
            inbox_dir: inbox.clone(),
            ..ReceiverConfig::default()
        };
        let mut rx = LocalReceiver::start(cfg).expect("start rx");
        let addr = rx.bound_addr();
        let offer = rx.current_offer();
        let client = TransferClient::new(addr);

        let img = b"P5\n2 2\n255\n\x01\x02\x03\x04".to_vec();
        let meta = ImageTransferMeta {
            project_id: "shirt-01".to_string(),
            piece_name: "Front Bodice".to_string(),
            piece_kind: "FrontBodice".to_string(),
            filename: "front.pgm".to_string(),
            mime_type: "image/x-portable-graymap".to_string(),
            sha256: sha256_hex(&img),
            calibration_status: "UNCALIBRATED".to_string(),
            capture_timestamp_unix: unix_timestamp_secs(),
            exif_orientation: 1,
            notes: "test".to_string(),
        };

        // Unpaired device must be rejected.
        let (code, _) = client
            .upload_image("m20-a", &"aa".repeat(32), &meta, &img)
            .expect("unpaired upload");
        assert_eq!(code, 401);

        // Wrong pairing code must be rejected.
        let bad_req = PairingRequest {
            protocol_version: PROTOCOL_VERSION.to_string(),
            device_id: "m20-a".to_string(),
            device_name: "Samsung Galaxy M20".to_string(),
            model: "SM-M205F".to_string(),
            pairing_code: if offer.pairing_code == "000000" {
                "111111".to_string()
            } else {
                "000000".to_string()
            },
            requested_at_unix: unix_timestamp_secs(),
        };
        let (code, _) = client.request_pairing(&bad_req).unwrap();
        assert_eq!(code, 403);

        // Valid pairing request waits for explicit desktop approval.
        let ok_req = PairingRequest {
            pairing_code: offer.pairing_code,
            ..bad_req
        };
        let (code, _) = client.request_pairing(&ok_req).unwrap();
        assert_eq!(code, 202);
        assert_eq!(rx.pending_pairs().len(), 1);
        let (code, _) = client.poll_pairing("m20-a").unwrap();
        assert_eq!(code, 202);

        let dev = rx.approve_device("m20-a").expect("approve");
        // Missing pickup code must fail with 403.
        let (code, _) = client.poll_pairing("m20-a").unwrap();
        assert_eq!(code, 403);
        let (code, dec_json) = client
            .poll_pairing_with_code("m20-a", &ok_req.pairing_code)
            .unwrap();
        assert_eq!(code, 200);
        let dec = PairingDecision::from_json(&dec_json).expect("decision json");
        assert!(dec.approved);
        assert_eq!(dec.shared_secret_hex.as_deref(), Some(dev.shared_secret_hex.as_str()));
        // Secret pickup is one-time only.
        let (code, _) = client
            .poll_pairing_with_code("m20-a", &ok_req.pairing_code)
            .unwrap();
        assert_eq!(code, 404);

        // First upload succeeds; second upload with same name keeps both (_2 suffix).
        let (code, _) = client
            .upload_image("m20-a", &dev.shared_secret_hex, &meta, &img)
            .unwrap();
        assert_eq!(code, 200);
        let (code, _) = client
            .upload_image("m20-a", &dev.shared_secret_hex, &meta, &img)
            .unwrap();
        assert_eq!(code, 200);
        let txs = rx.received_transfers();
        assert_eq!(txs.len(), 2);
        assert_ne!(txs[0].saved_path, txs[1].saved_path);

        // Package upload succeeds.
        let pkg_path = inbox.join("test.scancadcap.zip");
        build_capture_package(
            &pkg_path,
            "shirt-01",
            "T-Shirt",
            "Galaxy M20",
            unix_timestamp_secs(),
            "batch",
            &[(
                CapturePackageFile {
                    relative_path: "images/sleeve.pgm".to_string(),
                    piece_name: "Sleeve".to_string(),
                    piece_kind: "Sleeve".to_string(),
                    calibration_status: "UNCALIBRATED".to_string(),
                    sha256: String::new(),
                    byte_len: 0,
                    exif_orientation: 1,
                },
                img.clone(),
            )],
        )
        .unwrap();
        let pkg_bytes = fs::read(&pkg_path).unwrap();
        let (code, _) = client
            .upload_package("m20-a", &dev.shared_secret_hex, &pkg_bytes)
            .unwrap();
        assert_eq!(code, 200);

        // Revoked device is immediately blocked.
        rx.revoke_device("m20-a").unwrap();
        let (code, _) = client
            .upload_image("m20-a", &dev.shared_secret_hex, &meta, &img)
            .unwrap();
        assert_eq!(code, 403);

        rx.stop();
        let _ = fs::remove_dir_all(&inbox);
    }
}
