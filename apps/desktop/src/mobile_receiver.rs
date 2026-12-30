//! Desktop receiver controller state for **scanCAD Capture** (Android companion app).
//!
//! Security defaults:
//! - Disabled by default (never auto-starts a listening socket).
//! - Defaults to loopback (`127.0.0.1:47812`); operator chooses LAN bind explicitly.
//! - Pairing requests always wait for explicit Approve/Deny action.

use std::path::{Path, PathBuf};

use scancad_transfer_protocol::{
    extract_capture_package_verified, LocalReceiver, PairingOffer, PendingPairEntry,
    ReceiverConfig, ReceivedTransfer, TlsMode, TrustedDevice,
};

pub struct MobileReceiverState {
    pub bind_addr_input: String,
    pub desktop_name_input: String,
    pub inbox_dir_input: String,
    pub offline_package_input: String,
    pub tls_cert_path_input: String,
    pub tls_key_path_input: String,
    pub tls_cert_dir_input: String,
    pub tls_self_signed_enabled: bool,
    pub status_message: String,
    pub imported_from_package: Vec<PathBuf>,
    receiver: Option<LocalReceiver>,
    last_offer: Option<PairingOffer>,
}

impl Default for MobileReceiverState {
    fn default() -> Self {
        Self {
            bind_addr_input: "127.0.0.1:47812".to_string(),
            desktop_name_input: "scanCAD Desktop".to_string(),
            inbox_dir_input: "scancad_mobile_inbox".to_string(),
            offline_package_input: String::new(),
            tls_cert_path_input: String::new(),
            tls_key_path_input: String::new(),
            tls_cert_dir_input: "scancad_tls_identity".to_string(),
            tls_self_signed_enabled: false,
            status_message: "Receiver is stopped (disabled by default for privacy).".to_string(),
            imported_from_package: Vec::new(),
            receiver: None,
            last_offer: None,
        }
    }
}

impl MobileReceiverState {
    pub fn is_running(&self) -> bool {
        self.receiver.is_some()
    }

    pub fn is_tls_active(&self) -> bool {
        self.receiver
            .as_ref()
            .is_some_and(LocalReceiver::is_tls_active)
    }

    pub fn active_tls_fingerprint(&self) -> String {
        self.receiver
            .as_ref()
            .map(LocalReceiver::active_tls_fingerprint)
            .unwrap_or_default()
    }

    pub fn start(&mut self) -> Result<(), String> {
        if self.receiver.is_some() {
            return Ok(());
        }
        let bind_addr = self.bind_addr_input.trim().to_string();
        let tls_mode = if !self.tls_cert_path_input.trim().is_empty()
            && !self.tls_key_path_input.trim().is_empty()
        {
            TlsMode::RustlsPem {
                cert_path: PathBuf::from(self.tls_cert_path_input.trim()),
                key_path: PathBuf::from(self.tls_key_path_input.trim()),
            }
        } else if self.tls_self_signed_enabled {
            let mut sans = vec!["localhost".to_string(), "127.0.0.1".to_string()];
            if let Ok(sa) = bind_addr.parse::<std::net::SocketAddr>() {
                let ip = sa.ip().to_string();
                if !sa.ip().is_unspecified() && !sans.contains(&ip) {
                    sans.push(ip);
                }
            }
            TlsMode::RustlsSelfSigned {
                cert_dir: PathBuf::from(self.tls_cert_dir_input.trim()),
                dns_and_ip_sans: sans,
            }
        } else {
            TlsMode::DisabledLoopbackOnly
        };
        let cfg = ReceiverConfig {
            bind_addr,
            desktop_name: self.desktop_name_input.trim().to_string(),
            inbox_dir: PathBuf::from(self.inbox_dir_input.trim()),
            tls_mode,
            ..ReceiverConfig::default()
        };
        let rx = LocalReceiver::start(cfg).map_err(|e| e.to_string())?;
        let addr = rx.bound_addr();
        let tls_label = if rx.is_tls_active() {
            "TLS 1.2/1.3 active"
        } else {
            "loopback-only (no LAN)"
        };
        self.last_offer = Some(rx.current_offer());
        self.status_message = format!("Listening on {addr} ({tls_label}; explicit approval required).");
        self.receiver = Some(rx);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut rx) = self.receiver.take() {
            rx.stop();
            self.last_offer = None;
            self.status_message = "Receiver stopped cleanly.".to_string();
        }
    }

    pub fn bound_addr(&self) -> Option<String> {
        self.receiver.as_ref().map(LocalReceiver::bound_addr)
    }

    pub fn current_offer(&self) -> Option<PairingOffer> {
        self.receiver
            .as_ref()
            .map(LocalReceiver::current_offer)
            .or_else(|| self.last_offer.clone())
    }

    pub fn rotate_code(&mut self) {
        if let Some(rx) = &self.receiver {
            let offer = rx.rotate_pairing_code();
            self.last_offer = Some(offer.clone());
            self.status_message = format!("Generated new pairing code: {}", offer.pairing_code);
        }
    }

    pub fn pending_pairs(&self) -> Vec<PendingPairEntry> {
        self.receiver
            .as_ref()
            .map(LocalReceiver::pending_pairs)
            .unwrap_or_default()
    }

    pub fn trusted_devices(&self) -> Vec<TrustedDevice> {
        self.receiver
            .as_ref()
            .map(LocalReceiver::trusted_devices)
            .unwrap_or_default()
    }

    pub fn received_transfers(&self) -> Vec<ReceivedTransfer> {
        self.receiver
            .as_ref()
            .map(LocalReceiver::received_transfers)
            .unwrap_or_default()
    }

    pub fn approve_device(&mut self, device_id: &str) {
        if let Some(rx) = &self.receiver {
            match rx.approve_device(device_id) {
                Ok(dev) => {
                    self.status_message = format!("Approved '{}'.", dev.device_name);
                }
                Err(e) => {
                    self.status_message = format!("Approve failed: {e}");
                }
            }
        }
    }

    pub fn deny_device(&mut self, device_id: &str) {
        if let Some(rx) = &self.receiver {
            match rx.deny_device(device_id, "Denied by desktop operator") {
                Ok(()) => self.status_message = format!("Denied '{device_id}'."),
                Err(e) => self.status_message = format!("Deny failed: {e}"),
            }
        }
    }

    pub fn revoke_device(&mut self, device_id: &str) {
        if let Some(rx) = &self.receiver {
            match rx.revoke_device(device_id) {
                Ok(()) => self.status_message = format!("Revoked '{device_id}'."),
                Err(e) => self.status_message = format!("Revoke failed: {e}"),
            }
        }
    }

    pub fn import_offline_package(&mut self) -> Result<usize, String> {
        let pkg = Path::new(self.offline_package_input.trim());
        let dest = Path::new(self.inbox_dir_input.trim()).join("offline_imports");
        let (manifest, extracted) = extract_capture_package_verified(pkg, &dest)?;
        let count = extracted.len();
        self.imported_from_package.extend(extracted);
        self.status_message = format!(
            "Verified & imported {} file(s) from '{}'.",
            count, manifest.project_name
        );
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_receiver_starts_disabled_and_stops_cleanly() {
        let mut st = MobileReceiverState::default();
        assert!(!st.is_running());
        assert_eq!(st.bind_addr_input, "127.0.0.1:47812");

        st.bind_addr_input = "127.0.0.1:0".to_string();
        let inbox = std::env::temp_dir().join(format!("scancad_desk_mrx_{}", std::process::id()));
        st.inbox_dir_input = inbox.to_string_lossy().to_string();
        st.start().expect("start receiver");
        assert!(st.is_running());
        assert!(st.current_offer().is_some());
        st.stop();
        assert!(!st.is_running());
        let _ = std::fs::remove_dir_all(&inbox);
    }
}
