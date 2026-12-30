//! Axinom DRM: licences from a tenant's own licence services.

use std::sync::Arc;
use std::time::Duration;

use aes::Aes256;
use aes::cipher::{BlockEncrypt, KeyInit};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde_json::{Map, Value, json};
use sha2::Sha256;
use utopia_client::{Client, PublicInternet};
use x509_parser::certificate::X509Certificate;
use x509_parser::prelude::FromDer;
use zeroize::Zeroizing;

use super::{Drm, Policy, bytes, serves};
use crate::process::MASK;
use crate::{Cause, Error, Failure, Key, Protection, Result, System};

/// The header a request carries its License Service Message in, and the one a
/// refusal explains itself in.
const MESSAGE: &str = "X-AxDRM-Message";
const REASON: &str = "X-AxDrm-ErrorMessage";

/// PlayReady's licence request is a SOAP call, and says which.
const SOAP_ACTION: &str = "\"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense\"";

/// How much of a refusal's reason is kept.
const REASON_LENGTH: usize = 512;

/// What an Axinom DRM tenant is reached with, as its settings show it.
#[derive(Clone, Default)]
pub struct AxinomConfig {
    /// The ID of the communication key: a GUID.
    pub key_id: String,
    /// The communication key: 32 bytes in base64. Requests are signed with it and
    /// the content key is encrypted with it, so the tenant alone can read either.
    pub key: String,
    /// The `AcquireLicense` URL of the tenant's Widevine licence service.
    pub widevine: Option<String>,
    /// The `AcquireLicense` URL of the tenant's PlayReady licence service.
    pub playready: Option<String>,
    /// The `AcquireLicense` URL of the tenant's FairPlay licence service.
    pub fairplay: Option<String>,
    /// The FairPlay application certificate Apple issued, DER in base64. FairPlay is
    /// licensed only with it: a device cannot write a request without one.
    pub certificate: Option<String>,
}

impl std::fmt::Debug for AxinomConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AxinomConfig")
            .field("key_id", &self.key_id)
            .field("key", &MASK)
            .field("widevine", &self.widevine)
            .field("playready", &self.playready)
            .field("fairplay", &self.fairplay)
            .field("certificate", &self.certificate.is_some())
            .finish()
    }
}

/// Licences from [Axinom DRM](https://docs.axinom.com/services/drm/), for the
/// systems the tenant's licence services are named for.
///
/// A device's request goes to the service unchanged, with a License Service Message
/// beside it: a token signed with the communication key that carries the content
/// key, encrypted with the same key. The tenant stores no key and no policy for the
/// video, and a device never sees the message.
#[derive(Clone)]
pub struct Axinom {
    key_id: String,
    key: Zeroizing<[u8; 32]>,
    endpoints: Vec<(System, String)>,
    certificate: Option<Vec<u8>>,
    client: Client,
}

impl Axinom {
    /// A tenant, reached over the public internet alone: an endpoint that resolves
    /// to a private address is refused when it is asked.
    pub fn new(config: AxinomConfig) -> Result<Self> {
        if !guid(&config.key_id) {
            return Err(Error::input("The Axinom communication key ID has to be a GUID"));
        }
        // What the key was is not repeated: it is the secret.
        let key: [u8; 32] = STANDARD
            .decode(config.key.trim())
            .ok()
            .map(Zeroizing::new)
            .and_then(|key| key.as_slice().try_into().ok())
            .ok_or_else(|| Error::input("The Axinom communication key has to be 32 bytes in base64"))?;
        let certificate = config.certificate.filter(|certificate| !certificate.trim().is_empty());
        let certificate = certificate.map(|certificate| der(&certificate)).transpose()?;
        let endpoints = [
            (System::Widevine, config.widevine),
            (System::PlayReady, config.playready),
            // Without the certificate no device could ask.
            (System::FairPlay, config.fairplay.filter(|_| certificate.is_some())),
        ];
        Ok(Self {
            key_id: config.key_id.to_ascii_lowercase(),
            key: Zeroizing::new(key),
            endpoints: endpoints
                .into_iter()
                .filter_map(|(system, endpoint)| {
                    Some((system, endpoint.filter(|endpoint| !endpoint.trim().is_empty())?))
                })
                .collect(),
            certificate,
            client: Client::new()
                .with_destinations(Arc::new(PublicInternet::new()))
                .with_connect_timeout(Duration::from_secs(5))
                .with_timeout(Duration::from_secs(15))
                .with_follow_redirects(false),
        })
    }

    /// Asks through `client` instead, which then decides where a request may go and
    /// how long it may take.
    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    /// The License Service Message for one request: which key to license, the key
    /// itself, and what the licence allows.
    fn message(&self, system: System, protection: &Protection, policy: Option<&Policy>) -> Result<String> {
        let key = protection.key();
        let mut inline = Map::new();
        inline.insert("id".into(), json!(key.uuid()));
        inline.insert("encrypted_key".into(), json!(STANDARD.encode(self.wrap(key))));
        if system == System::FairPlay {
            // FairPlay hands the IV over with the key, so the service has to be told it.
            let iv = key.iv().filter(|iv| iv.len() == 32);
            let iv = iv.ok_or_else(|| Error::input("FairPlay needs a key with a 16-byte IV"))?;
            inline.insert("iv".into(), json!(STANDARD.encode(bytes(iv))));
        }
        let mut message = Map::new();
        message.insert("type".into(), json!("entitlement_message"));
        message.insert("version".into(), json!(2));
        message.insert("content_keys_source".into(), json!({ "inline": [inline] }));
        let mut license = Map::new();
        if let Some(policy) = policy {
            if policy.duration > 0 {
                license.insert("duration".into(), json!(policy.duration));
            }
            if policy.persistent {
                license.insert("allow_persistence".into(), json!(true));
            }
        }
        if !license.is_empty() {
            message.insert("license".into(), Value::Object(license));
        }
        Ok(self.sign(&json!({ "version": 1, "com_key_id": self.key_id, "message": message })))
    }

    /// The content key as the tenant reads it: AES-256-CBC under the communication
    /// key, without padding, with the key ID as the IV. A key is one block.
    fn wrap(&self, key: &Key) -> [u8; 16] {
        let (value, id) = (Zeroizing::new(bytes(key.value())), bytes(key.id()));
        let mut block = aes::Block::default();
        for (index, byte) in block.iter_mut().enumerate() {
            *byte = value[index] ^ id[index];
        }
        Aes256::new_from_slice(self.key.as_slice())
            .expect("the communication key is 32 bytes")
            .encrypt_block(&mut block);
        block.into()
    }

    /// `payload` as a JWT signed with the communication key (HS256). It carries no
    /// `iat`: the service reads none of the registered claims.
    fn sign(&self, payload: &Value) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
        let signed = format!("{header}.{}", URL_SAFE_NO_PAD.encode(payload.to_string()));
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(self.key.as_slice()).expect("HMAC takes any key length");
        mac.update(signed.as_bytes());
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
    }
}

impl std::fmt::Debug for Axinom {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Axinom")
            .field("key_id", &self.key_id)
            .field("key", &MASK)
            .field("endpoints", &self.endpoints)
            .field("certificate", &self.certificate.is_some())
            .finish()
    }
}

#[async_trait]
impl Drm for Axinom {
    fn name(&self) -> &'static str {
        "axinom"
    }

    fn systems(&self) -> Vec<System> {
        self.endpoints.iter().map(|(system, _)| *system).collect()
    }

    async fn license(
        &self,
        system: System,
        challenge: &[u8],
        protection: &Protection,
        policy: Option<&Policy>,
    ) -> Result<Vec<u8>> {
        serves(self, system, protection)?;
        if challenge.is_empty() {
            return Err(Error::input("The licence request is empty"));
        }
        let endpoint = self.endpoints.iter().find(|(served, _)| *served == system).map(|(_, endpoint)| endpoint);
        let endpoint =
            endpoint.ok_or_else(|| Error::unsupported(format!("\"axinom\" does not license {}", system.name())))?;
        let message = self.message(system, protection, policy)?;
        let mut request = self.client.post(endpoint.as_str()).header(MESSAGE, message);
        request = match system {
            System::PlayReady => {
                request.header("content-type", "text/xml; charset=utf-8").header("SOAPAction", SOAP_ACTION)
            }
            _ => request.header("content-type", "application/octet-stream"),
        };
        let name = system.name();
        let response = request.body(challenge.to_vec()).send().await;
        let response = response
            .map_err(|error| refused(format!("Axinom could not be asked for the {name} licence: {error}"), ""))?;
        let status = response.status();
        if !status.is_success() {
            let reason = response.headers().get(REASON).and_then(|reason| reason.to_str().ok()).unwrap_or_default();
            return Err(refused(format!("Axinom refused the {name} licence with status {}", status.as_u16()), reason));
        }
        let licence = response.into_body();
        if licence.is_empty() {
            return Err(refused(format!("Axinom answered the {name} licence request with nothing"), ""));
        }
        Ok(licence.to_vec())
    }

    fn certificate(&self) -> Result<Vec<u8>> {
        self.certificate.clone().ok_or_else(|| Error::unsupported("\"axinom\" has no FairPlay certificate"))
    }
}

/// The service did not license. `reason` is what it said, which is for whoever
/// runs the tenant and not for the device that asked.
fn refused(message: String, reason: &str) -> Error {
    let mut failure = Failure::new(Cause::Service, message);
    failure.output = reason.chars().take(REASON_LENGTH).collect();
    Error::Runtime(failure)
}

/// Whether `value` is written as a GUID: `8-4-4-4-12` hex digits.
fn guid(value: &str) -> bool {
    let groups: Vec<&str> = value.split('-').collect();
    groups.iter().map(|group| group.len()).eq([8, 4, 4, 4, 12])
        && groups.iter().all(|group| group.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// The certificate's DER, when `certificate` is one in base64. A private key
/// pasted in its place is refused: it must never be served.
fn der(certificate: &str) -> Result<Vec<u8>> {
    let refusal = || Error::input("The FairPlay certificate has to be an X.509 certificate, DER in base64");
    let compact: String = certificate.split_whitespace().collect();
    let der = STANDARD.decode(compact).map_err(|_| refusal())?;
    match X509Certificate::from_der(&der) {
        // Nothing may follow the certificate: these bytes are served as they are.
        Ok(([], _)) => Ok(der),
        _ => Err(refusal()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guid_is_five_groups_of_hex() {
        assert!(guid("aa0151d7-081c-4699-a049-fc584556c9d2"));
        assert!(guid("AA0151D7-081C-4699-A049-FC584556C9D2"));
        for other in
            ["", "aa0151d7081c4699a049fc584556c9d2", "aa0151d7-081c-4699-a049-fc584556c9dz", "aa0151d7-081c-4699-a049"]
        {
            assert!(!guid(other), "{other}");
        }
    }
}
