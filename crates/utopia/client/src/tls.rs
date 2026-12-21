//! TLS protocol versions and `rustls` client configuration.

use std::path::PathBuf;
use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};

use crate::Error;

/// Minimum TLS protocol version accepted by the client.
///
/// `rustls` supports TLS 1.2 and TLS 1.3 only; TLS 1.0 and 1.1 are retired
/// (RFC 8996) and never negotiated.
///
/// PHP: `Utopia\Client\Tls`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tls {
    /// TLS 1.2 or newer (default).
    #[default]
    V1_2,
    /// TLS 1.3 only.
    V1_3,
}

#[derive(Debug, Clone)]
pub(crate) struct TlsSettings {
    pub verify: bool,
    pub custom_ca_path: Option<PathBuf>,
    pub custom_ca_pem: Option<Vec<u8>>,
    pub client_cert: Option<ClientCertificate>,
    pub min_version: Tls,
}

#[derive(Debug, Clone)]
pub(crate) enum ClientCertificate {
    Files { cert: PathBuf, key: PathBuf },
    Pem { cert: Vec<u8>, key: Vec<u8> },
}

impl Default for TlsSettings {
    fn default() -> Self {
        Self { verify: true, custom_ca_path: None, custom_ca_pem: None, client_cert: None, min_version: Tls::V1_2 }
    }
}

impl TlsSettings {
    /// Builds a `rustls::ClientConfig` with an explicit `aws-lc-rs` provider so
    /// nothing relies on process-wide default provider installation.
    pub(crate) fn build(&self) -> Result<ClientConfig, Error> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let versions: &[&rustls::SupportedProtocolVersion] = match self.min_version {
            Tls::V1_2 => &[&rustls::version::TLS13, &rustls::version::TLS12],
            Tls::V1_3 => &[&rustls::version::TLS13],
        };
        let builder = ClientConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(versions)
            .map_err(|e| Error::InvalidRequest(format!("TLS setup failed: {e}")))?;

        let with_verifier = if !self.verify {
            builder.dangerous().with_custom_certificate_verifier(Arc::new(NoCertificateVerification {
                algorithms: provider.signature_verification_algorithms,
            }))
        } else {
            let mut roots = RootCertStore::empty();
            if let Some(pem) = &self.custom_ca_pem {
                load_certs_from_slice(pem, &mut roots)?;
            } else if let Some(path) = &self.custom_ca_path {
                load_certs_from_file(path, &mut roots)?;
            } else {
                roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            }
            builder.with_root_certificates(roots)
        };

        let config = match &self.client_cert {
            Some(ClientCertificate::Files { cert, key }) => {
                let certs = read_cert_chain_file(cert)?;
                let key = PrivateKeyDer::from_pem_file(key).map_err(|e| {
                    Error::InvalidRequest(format!("Cannot read client private key '{}': {e}", key.display()))
                })?;
                with_verifier
                    .with_client_auth_cert(certs, key)
                    .map_err(|e| Error::InvalidRequest(format!("Invalid client certificate: {e}")))?
            }
            Some(ClientCertificate::Pem { cert, key }) => {
                let certs = read_cert_chain_slice(cert)?;
                let key = PrivateKeyDer::from_pem_slice(key)
                    .map_err(|e| Error::InvalidRequest(format!("Cannot read client private key PEM: {e}")))?;
                with_verifier
                    .with_client_auth_cert(certs, key)
                    .map_err(|e| Error::InvalidRequest(format!("Invalid client certificate: {e}")))?
            }
            None => with_verifier.with_no_client_auth(),
        };

        Ok(config)
    }
}

fn load_certs_from_file(path: &std::path::Path, roots: &mut RootCertStore) -> Result<(), Error> {
    let iter = CertificateDer::pem_file_iter(path)
        .map_err(|e| Error::InvalidRequest(format!("Cannot read CA bundle '{}': {e}", path.display())))?;
    let mut added = 0usize;
    for entry in iter {
        let cert =
            entry.map_err(|e| Error::InvalidRequest(format!("Invalid certificate in '{}': {e}", path.display())))?;
        roots
            .add(cert)
            .map_err(|e| Error::InvalidRequest(format!("Rejected certificate in '{}': {e}", path.display())))?;
        added += 1;
    }
    if added == 0 {
        return Err(Error::InvalidRequest(format!("CA bundle '{}' contains no certificates.", path.display())));
    }
    Ok(())
}

fn load_certs_from_slice(pem: &[u8], roots: &mut RootCertStore) -> Result<(), Error> {
    let mut added = 0usize;
    for entry in CertificateDer::pem_slice_iter(pem) {
        let cert = entry.map_err(|e| Error::InvalidRequest(format!("Invalid certificate in CA PEM: {e}")))?;
        roots.add(cert).map_err(|e| Error::InvalidRequest(format!("Rejected certificate in CA PEM: {e}")))?;
        added += 1;
    }
    if added == 0 {
        return Err(Error::InvalidRequest("CA PEM contains no certificates.".to_owned()));
    }
    Ok(())
}

fn read_cert_chain_file(path: &std::path::Path) -> Result<Vec<CertificateDer<'static>>, Error> {
    let iter = CertificateDer::pem_file_iter(path)
        .map_err(|e| Error::InvalidRequest(format!("Cannot read client certificate '{}': {e}", path.display())))?;
    let mut certs = Vec::new();
    for entry in iter {
        certs.push(
            entry.map_err(|e| {
                Error::InvalidRequest(format!("Invalid client certificate in '{}': {e}", path.display()))
            })?,
        );
    }
    if certs.is_empty() {
        return Err(Error::InvalidRequest(format!(
            "Client certificate '{}' contains no certificates.",
            path.display()
        )));
    }
    Ok(certs)
}

fn read_cert_chain_slice(pem: &[u8]) -> Result<Vec<CertificateDer<'static>>, Error> {
    let mut certs = Vec::new();
    for entry in CertificateDer::pem_slice_iter(pem) {
        certs.push(entry.map_err(|e| Error::InvalidRequest(format!("Invalid client certificate PEM: {e}")))?);
    }
    if certs.is_empty() {
        return Err(Error::InvalidRequest("Client certificate PEM contains no certificates.".to_owned()));
    }
    Ok(certs)
}

/// Accepts any server certificate when [`crate::Client::with_ssl_verification`]
/// is explicitly set to `false`.
#[derive(Debug)]
struct NoCertificateVerification {
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for NoCertificateVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use rustls::NamedGroup;

    use super::{ClientConfig, Tls, TlsSettings};

    const CA_CERT: &[u8] = b"\
-----BEGIN CERTIFICATE-----
MIIBYzCCAQqgAwIBAgICEAAwCgYIKoZIzj0EAwIwGTEXMBUGA1UEAwwOVXRvcGlh
IFRlc3QgQ0EwHhcNMjAwMTAxMDAwMDAwWhcNNDkxMjMxMjM1OTU5WjAZMRcwFQYD
VQQDDA5VdG9waWEgVGVzdCBDQTBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABJyR
6dLfr9NCEzj7JNpL+lgN22rRUKARTWTot6Dmkn/Vr1ae5ueRcnHUlbY2kiEWHH4+
jhD9yIWM0dqRKQmWmB6jQjBAMA8GA1UdEwEB/wQFMAMBAf8wDgYDVR0PAQH/BAQD
AgEGMB0GA1UdDgQWBBRbdDehqhu9nfV+/LOh6CqRXRF6uzAKBggqhkjOPQQDAgNH
ADBEAiBQzrz2W4Niu8IYGKy4lhF6bdYBe8UY2Da9Y1azom4I/AIgbfkNRkqomzpk
ID6uw4dnxUtpKqjNiYznSGBUM5lNgeI=
-----END CERTIFICATE-----
";

    fn first_group(config: &ClientConfig) -> NamedGroup {
        config.crypto_provider().kx_groups.first().expect("the provider offers a key exchange group").name()
    }

    #[test]
    fn default_settings_offer_x25519mlkem768_first() {
        let config = TlsSettings::default().build().unwrap();
        assert_eq!(first_group(&config), NamedGroup::X25519MLKEM768);
    }

    #[test]
    fn tls13_only_settings_offer_x25519mlkem768_first() {
        let config = TlsSettings { min_version: Tls::V1_3, ..TlsSettings::default() }.build().unwrap();
        assert_eq!(first_group(&config), NamedGroup::X25519MLKEM768);
    }

    #[test]
    fn unverified_settings_offer_x25519mlkem768_first() {
        let config = TlsSettings { verify: false, ..TlsSettings::default() }.build().unwrap();
        assert_eq!(first_group(&config), NamedGroup::X25519MLKEM768);
    }

    #[test]
    fn custom_ca_pem_settings_offer_x25519mlkem768_first() {
        let config = TlsSettings { custom_ca_pem: Some(CA_CERT.to_vec()), ..TlsSettings::default() }.build().unwrap();
        assert_eq!(first_group(&config), NamedGroup::X25519MLKEM768);
    }

    #[test]
    fn custom_ca_path_settings_offer_x25519mlkem768_first() {
        let path = std::env::temp_dir().join(format!("utopia-client-ca-{}.pem", std::process::id()));
        std::fs::write(&path, CA_CERT).unwrap();
        let config = TlsSettings { custom_ca_path: Some(path.clone()), ..TlsSettings::default() }.build();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(first_group(&config.unwrap()), NamedGroup::X25519MLKEM768);
    }
}
