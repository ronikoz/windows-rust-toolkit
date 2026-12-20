//! Session-only review of Windows RDP certificate errors. No OS trust store writes.
use super::super::sessions::Review;
use super::{Output, SyncSender};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
    CertificateError, ClientConfig, DigitallySignedStruct, Error, SignatureScheme,
};
use rustls_platform_verifier::Verifier;
use sha2::{Digest, Sha256};
use std::{
    sync::{mpsc, Arc},
    time::Duration,
};

#[derive(Debug)]
struct Reviewer {
    platform: Verifier,
    provider: Arc<rustls::crypto::CryptoProvider>,
    tx: SyncSender<Output>,
    destination: String,
}

pub(super) fn configure(
    mut cfg: ClientConfig,
    tx: SyncSender<Output>,
    host: &str,
    port: u16,
) -> Result<ClientConfig, &'static str> {
    let provider = cfg.crypto_provider().clone();
    let platform = Verifier::new(provider.clone()).map_err(|_| "Platform verifier")?;
    cfg.dangerous().set_certificate_verifier(Arc::new(Reviewer {
        platform,
        provider,
        tx,
        destination: format!("{host}:{port}"),
    }));
    Ok(cfg)
}

// Certificate fields are untrusted. Never interpret a field as dialog instructions.
fn label(text: &str) -> String {
    text.chars()
        .take(100)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}
impl ServerCertVerifier for Reviewer {
    fn verify_server_cert(
        &self,
        leaf: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let error = match self
            .platform
            .verify_server_cert(leaf, chain, name, ocsp, now)
        {
            Ok(ok) => return Ok(ok),
            Err(e) => e,
        };
        let Ok(([], cert)) = x509_parser::parse_x509_certificate(leaf.as_ref()) else {
            return Err(error);
        };
        // Windows must still validate the requested name, time, EKU and chain policy.
        // The candidate anchor is the exact peer leaf for this handshake only.
        let candidate = if matches!(
            error,
            Error::InvalidCertificate(CertificateError::UnknownIssuer)
        ) && cert.subject() == cert.issuer()
            && cert.validity().is_valid()
        {
            Some(
                Verifier::new_with_extra_roots([leaf.clone().into_owned()], self.provider.clone())
                    .and_then(|verifier| verifier.verify_server_cert(leaf, chain, name, ocsp, now)),
            )
        } else {
            None
        };
        let reason = match candidate
            .as_ref()
            .and_then(|v| v.as_ref().err())
            .unwrap_or(&error)
        {
            Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            ) => "The certificate name does not match the requested host.",
            Error::InvalidCertificate(CertificateError::UnknownIssuer) => {
                "Windows does not trust this certificate issuer."
            }
            Error::InvalidCertificate(
                CertificateError::Expired | CertificateError::ExpiredContext { .. },
            ) => "The certificate has expired.",
            Error::InvalidCertificate(CertificateError::Revoked) => {
                "The certificate has been revoked."
            }
            _ => "Windows could not validate the certificate.",
        };
        let names = cert
            .subject_alternative_name()
            .ok()
            .flatten()
            .map(|san| {
                san.value
                    .general_names
                    .iter()
                    .filter_map(|n| match n {
                        x509_parser::extensions::GeneralName::DNSName(d) => Some(label(d)),
                        _ => None,
                    })
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "None".into());
        let hash = Sha256::digest(leaf.as_ref())
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":");
        let mut text=format!("Requested server: {}\n{reason}\n\nSubject: {}\nDNS names (first 3): {}\nIssuer: {}\nValid: {} to {}\n\nSHA-256 fingerprint\n{}\n{}\n\n",self.destination,label(&cert.subject().to_string()),names,label(&cert.issuer().to_string()),cert.validity().not_before,cert.validity().not_after,&hash[..47],&hash[48..]);
        if let Some(Ok(verified)) = candidate {
            text.push_str("Compare the entire fingerprint with your server administrator using a separate trusted channel. If unsure, choose No. Approval expires after 30 seconds.\n\nTrust this exact certificate for this connection only? Nothing will be installed or remembered.");
            let (decision, response) = mpsc::sync_channel(1);
            if self
                .tx
                .try_send(Output::Review(Review {
                    text,
                    decision: Some(decision),
                }))
                .is_ok()
                && response.recv_timeout(Duration::from_secs(30)) == Ok(true)
            {
                return Ok(verified);
            }
        } else {
            text.push_str("Connection blocked. Ask the administrator to correct the certificate or use the matching server name.");
            let _ = self.tx.try_send(Output::Review(Review {
                text,
                decision: None,
            }));
            if let Some(Err(e)) = candidate {
                return Err(e);
            }
        }
        Err(error)
    }
    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.platform.verify_tls12_signature(msg, cert, sig)
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.platform.verify_tls13_signature(msg, cert, sig)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.platform.supported_verify_schemes()
    }
}
