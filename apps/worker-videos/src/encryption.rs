//! How a stored file is encrypted (`Appwrite\Storage\Encryption`). Files written before segmented
//! encryption keep one AES-128-GCM envelope over the whole file. Segmented files have their own
//! random key, wrapped in the file's metadata by `_APP_OPENSSL_KEY_V*` or by the project's key.

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Aes256Gcm, Nonce, Tag};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value};
use utopia_compression::{Algorithm, Gzip, Zstd};
use utopia_database::{Database, Document};
use utopia_storage::{Cipher, Device, Local};
use zeroize::Zeroizing;

use crate::document::Attributes;
use crate::failure::{Error, Result};

const IV: usize = 12;
const TAG: usize = 16;

/// `APP_LIMIT_UPLOAD_CHUNK_SIZE`.
const CHUNK: i64 = 5 * 1024 * 1024;

/// `_APP_OPENSSL_KEY_V<version>`, empty when it is not set.
pub type Masters = fn(&str) -> String;

/// Reads the environment, as `Appwrite\Auth\EncryptionKey` does.
pub fn masters(version: &str) -> String {
    std::env::var(format!("_APP_OPENSSL_KEY_V{version}")).unwrap_or_default()
}

/// A stored file and what opens it.
pub struct Encryption<'a> {
    pub file: &'a Document,
    /// The internal ID of the project the file belongs to.
    pub project: &'a str,
    pub platform: &'a Database,
    pub masters: Masters,
}

impl Encryption<'_> {
    pub fn encrypted(&self) -> bool {
        !self.file.text("openSSLCipher").is_empty()
    }

    /// The compression a file is stored under, if any.
    pub fn compression(&self) -> Option<String> {
        Some(self.file.text("algorithm")).filter(|name| !matches!(name.as_str(), "" | "none"))
    }

    /// Whether the file is encrypted in segments and not compressed, so that it can be read by range.
    pub fn segmented(&self) -> bool {
        self.file.text("openSSLCipher") == Cipher::NAME && self.compression().is_none()
    }

    /// Writes the plain file to `target` on `local`.
    pub async fn copy(&self, device: &dyn Device, local: &Local, target: &str) -> Result<()> {
        let path = self.file.text("path");
        let mime = self.file.text("mimeType");
        if !self.encrypted() && self.compression().is_none() {
            if !device.copy(&path, target, Some(local), utopia_storage::COPY_CHUNK_SIZE).await? {
                return Err(Error::other(format!("Unable to transfer source to {target}")));
            }
            return Ok(());
        }
        if self.segmented() {
            // Decrypted segment by segment, so a source of any size is never held whole in memory.
            let size = self.file.integer("sizeOriginal");
            return Ok(self.cipher().await?.copy(device, &path, size, local, target, &mime, CHUNK).await?);
        }
        // One envelope over the whole file, possibly compressed, so it is read whole.
        let mut data = device.read(&path, 0, None, None, None).await?.bytes().await?.to_vec();
        if self.encrypted() {
            data = self.decrypt(data).await?;
        }
        // Files stored above the read buffer before 1.5.0 name an algorithm they were never
        // compressed with: when their bytes do not decompress they are the source already.
        let plain = match self.compression().as_deref() {
            Some("zstd") => Zstd::default().decompress(&data).ok(),
            Some("gzip") => Gzip.decompress(&data).ok(),
            _ => None,
        };
        if let Some(plain) = plain.filter(|plain| !plain.is_empty() || self.file.integer("sizeOriginal") == 0) {
            data = plain;
        }
        local.write(target, data.into(), &mime).await?;
        Ok(())
    }

    async fn decrypt(&self, data: Vec<u8>) -> Result<Vec<u8>> {
        let cipher = self.file.text("openSSLCipher");
        if cipher == Cipher::NAME {
            return Ok(self.cipher().await?.decrypt(&data, 0, true)?);
        }
        let open = || {
            if cipher != "aes-128-gcm" {
                return None;
            }
            let master = Zeroizing::new((self.masters)(&self.file.text("openSSLVersion")));
            // OpenSSL cuts a key that is too long and pads a short one with zeroes.
            let mut key = Zeroizing::new([0; 16]);
            let length = master.len().min(key.len());
            key[..length].copy_from_slice(&master.as_bytes()[..length]);
            let iv: [u8; IV] = hex::decode(self.file.text("openSSLIV")).ok()?.try_into().ok()?;
            let tag: [u8; TAG] = hex::decode(self.file.text("openSSLTag")).ok()?.try_into().ok()?;
            let mut plain = STANDARD.decode(&data).ok()?;
            Aes128Gcm::new((&*key).into())
                .decrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut plain, Tag::from_slice(&tag))
                .ok()?;
            Some(plain)
        };
        open().ok_or_else(|| Error::other(format!("Failed to decrypt file {}", self.file.id())))
    }

    /// The file's own key, unwrapped.
    async fn cipher(&self) -> Result<Cipher> {
        let id = self.file.id();
        let metadata = match self.file.json().remove("metadata") {
            Some(Value::String(text)) => serde_json::from_str(&text).unwrap_or_default(),
            Some(metadata) => metadata,
            None => Value::Null,
        };
        let envelope = metadata.get("encryption").and_then(Value::as_object);
        let envelope = envelope.ok_or_else(|| Error::other(format!("File {id} has no encryption key")))?;
        // Present at all: a null project key must not fall back to the master key.
        if envelope.contains_key("projectKey") {
            return self.project_keyed(envelope).await;
        }
        let version = match envelope.get("version") {
            Some(Value::String(version)) => version.clone(),
            Some(Value::Number(version)) => version.to_string(),
            _ => String::new(),
        };
        let master = Zeroizing::new((self.masters)(&version));
        let wrapped = envelope.get("key").and_then(Value::as_str).and_then(|key| STANDARD.decode(key).ok());
        wrapped
            .filter(|_| !master.is_empty())
            .and_then(|wrapped| Cipher::unwrap(&wrapped, master.as_bytes()).ok())
            .ok_or_else(|| {
                Error::other(format!(
                    "Unable to unwrap the file key. Please check _APP_OPENSSL_KEY_V{version} in .env file."
                ))
            })
    }

    /// A key wrapped by a project key opens only with a key of the project the file belongs to.
    async fn project_keyed(&self, envelope: &Map<String, Value>) -> Result<Cipher> {
        let refuse = |why: &str| Error::other(format!("Unable to unwrap the key of file {}: {why}.", self.file.id()));
        if envelope.keys().any(|field| !matches!(field.as_str(), "key" | "projectKey")) {
            return Err(refuse("its envelope has unexpected fields"));
        }
        let version = envelope["projectKey"]
            .as_str()
            .and_then(|name| name.split_once(':'))
            .filter(|(project, _)| !project.is_empty() && *project == self.project)
            .filter(|(_, version)| version.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|(_, version)| version.parse::<u64>().ok())
            .ok_or_else(|| refuse("it is not wrapped by a key of this project"))?;
        let project_key = self.project_key(version).await?;
        let wrapped = envelope.get("key").and_then(Value::as_str).and_then(|key| STANDARD.decode(key).ok());
        let key = wrapped
            .filter(|wrapped| wrapped.len() == IV + 32 + TAG)
            .and_then(|wrapped| open(&project_key, &wrapped, b""))
            .ok_or_else(|| refuse(&format!("it does not open with project key {}:{version}", self.project)))?;
        Ok(Cipher::new(&key)?)
    }

    /// `Appwrite\Encryption\Project\Keys::get()` with `Wrapper\Env`.
    async fn project_key(&self, version: u64) -> Result<Zeroizing<Vec<u8>>> {
        unwrap_key(self.platform, self.masters, self.project, version).await.map_err(Error::other)
    }
}

/// `Appwrite\Encryption\Project\Keys::get()` with `Wrapper\Env`.
pub(crate) async fn unwrap_key(
    platform: &Database,
    masters: Masters,
    project: &str,
    version: u64,
) -> Result<Zeroizing<Vec<u8>>, String> {
    let id = format!("{project}-{version}");
    let row = platform.get_document("projectKeys", &id, Vec::new(), false).await.map_err(|error| error.to_string())?;
    if row.is_empty() {
        return Err(format!("Unable to load the project key: Project key {id} not found."));
    }
    for (field, supported) in [("wrapper", "env"), ("algorithm", "aes-256-gcm")] {
        let actual = row.text(field);
        if actual != supported {
            return Err(format!("Project key {id} has {field} {actual}, not {supported}."));
        }
    }
    let master_version = row.text("wrapperVersion");
    let master = Zeroizing::new(masters(&master_version));
    let master = STANDARD
        .decode(master.as_bytes())
        .ok()
        .map(Zeroizing::new)
        .filter(|master| master.len() == 32)
        .ok_or_else(|| format!("_APP_OPENSSL_KEY_V{master_version} must be 32 random bytes in base64."))?;
    let context = format!("appwrite/project-key/1|{project}|{version}");
    STANDARD
        .decode(row.text("wrappedKey"))
        .ok()
        .and_then(|wrapped| open(&master, &wrapped, context.as_bytes()))
        .filter(|key| key.len() == 32)
        .ok_or_else(|| format!("Project key {id} does not open with master key version {master_version}."))
}

/// What AES-256-GCM sealed as its IV, the ciphertext and its tag.
fn open(key: &[u8], sealed: &[u8], context: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (iv, rest) = sealed.split_at_checked(IV)?;
    let (sealed, tag) = rest.split_at_checked(rest.len().checked_sub(TAG)?)?;
    let mut plain = Zeroizing::new(sealed.to_vec());
    Aes256Gcm::new_from_slice(key)
        .ok()?
        .decrypt_in_place_detached(Nonce::from_slice(iv), context, &mut plain, Tag::from_slice(tag))
        .ok()?;
    Some(plain)
}
