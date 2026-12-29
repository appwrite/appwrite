//! The key a protected rendition is encrypted with, and how it is kept.
//!
//! A video has one content key for each encryption scheme, in `videosDrmKeys`. The worker makes it
//! the first time a rendition needs it, and every later rendition of the video is encrypted with the
//! same one, so a licence for the video opens all of them and no other video. The key is stored
//! through the `encrypt` filter, as the API reads it (`app/init/database/filters.php`).

use std::sync::Arc;

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Aes256Gcm, Nonce, Tag};
use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value as Json, json};
use utopia_database::database::Filter;
use utopia_database::value::{Value, to_text};
use utopia_database::{Database, Document, Kind, Query, id};
use utopia_video::{Key, Protection, Scheme};
use zeroize::Zeroizing;

use crate::document::{self, Attributes as _};
use crate::encryption::{self, Masters};
use crate::failure::{Error, Result};
use crate::job::Job;

const IV: usize = 12;
const TAG: usize = 16;
const METHOD: &str = "aes-128-gcm";
/// `Project\Cipher::FIELDS`: a value naming a project key carries only these.
const PROJECT_FIELDS: [&str; 4] = ["data", "iv", "tag", "key"];

/// The `encrypt` filter: a project's key on a project database, AES-128-GCM under
/// `_APP_OPENSSL_KEY_V<version>` in a dedicated one, as `app/init/database/filters.php` writes.
pub struct Encrypt {
    masters: Masters,
    /// The version new values are encrypted under (`_APP_OPENSSL_KEY_CURRENT`).
    current: String,
    /// The platform database, which holds the `projectKeys` rows. Dedicated databases keep the server key.
    platform: Option<Database>,
}

impl Encrypt {
    pub fn new(masters: Masters, current: &str) -> Self {
        let current = current.trim();
        Self { masters, current: if matches!(current, "" | "0") { "1" } else { current }.to_owned(), platform: None }
    }

    /// Reads project keys from `platform`.
    pub fn platform(mut self, platform: Database) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Makes this the filter every database of the process encrypts with.
    pub fn register(self) {
        Database::add_filter("encrypt", Arc::new(self));
    }

    /// The cipher `_APP_OPENSSL_KEY_V<version>` gives, when it is set. OpenSSL cuts a key that is too
    /// long and pads a short one with zeroes.
    fn cipher(&self, version: &str) -> Option<Aes128Gcm> {
        let master = Zeroizing::new((self.masters)(version));
        if master.is_empty() {
            return None;
        }
        let mut key = Zeroizing::new([0; 16]);
        let length = master.len().min(key.len());
        key[..length].copy_from_slice(&master.as_bytes()[..length]);
        Some(Aes128Gcm::new((&*key).into()))
    }

    fn seal(&self, plain: &[u8]) -> Result<String, String> {
        let version = &self.current;
        let cipher = self
            .cipher(version)
            .ok_or_else(|| format!("_APP_OPENSSL_KEY_V{version} is not configured, refusing to encrypt."))?;
        let iv = utopia_auth::random_bytes(IV);
        let mut sealed = plain.to_vec();
        let tag = cipher
            .encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut sealed)
            .map_err(|error| format!("Unable to encrypt: {error}"))?;
        let stored = json!({
            "data": STANDARD.encode(&sealed), "method": METHOD, "iv": hex::encode(iv), "tag": hex::encode(tag),
            "version": version,
        });
        Ok(stored.to_string())
    }

    /// What `stored` was made from; `None` when it does not open, which PHP reads as `false`. A value
    /// under a project key is not opened here.
    fn open(&self, stored: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        let Ok(Json::Object(fields)) = serde_json::from_str::<Json>(stored) else { return Ok(None) };
        if fields.contains_key("key") {
            return Ok(None);
        }
        let text = |name: &str| fields.get(name).and_then(Json::as_str);
        let version = match fields.get("version") {
            Some(Json::String(version)) => version.clone(),
            Some(Json::Number(version)) => version.to_string(),
            _ => return Ok(None),
        };
        let open = || {
            let cipher = self.cipher(&version).filter(|_| text("method") == Some(METHOD))?;
            let iv: [u8; IV] = hex::decode(text("iv")?).ok()?.try_into().ok()?;
            let tag: [u8; TAG] = hex::decode(text("tag")?).ok()?.try_into().ok()?;
            let mut plain = Zeroizing::new(STANDARD.decode(text("data")?).ok()?);
            cipher.decrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut plain, Tag::from_slice(&tag)).ok()?;
            Some(plain)
        };
        Ok(open())
    }

    /// `Project\Cipher::encrypt()` of `plain` with the current key of the project that owns the row.
    async fn seal_for_project(&self, plain: &[u8], database: &Database, collection: &str) -> Result<String, String> {
        let project = owner(database, collection)?;
        let version = self.current_version(database, &project).await?;
        let key = self.project_key(&project, version).await?;
        if key.len() != 32 {
            return Err("Project key is not 32 bytes.".to_owned());
        }
        let iv = utopia_auth::random_bytes(IV);
        let mut sealed = plain.to_vec();
        let tag = Aes256Gcm::new_from_slice(&key)
            .map_err(|_| "Project key is not 32 bytes.".to_owned())?
            .encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut sealed)
            .map_err(|error| format!("Unable to encrypt: {error}"))?;
        let stored = json!({
            "data": STANDARD.encode(&sealed), "iv": hex::encode(iv), "tag": hex::encode(tag),
            "key": format!("{project}:{version}"),
        });
        Ok(stored.to_string())
    }

    /// `Project\Cipher::decrypt()` of a stored value that names a project key.
    async fn open_for_project(
        &self,
        fields: &Map<String, Json>,
        database: &Database,
        collection: &str,
        attribute: &str,
    ) -> Result<Zeroizing<Vec<u8>>, String> {
        let name = format!("{collection}.{attribute}");
        let project = owner(database, collection)?;
        let unexpected: Vec<&str> =
            fields.keys().map(String::as_str).filter(|field| !PROJECT_FIELDS.contains(field)).collect();
        if !unexpected.is_empty() {
            return Err(format!("Encrypted value of {name} carries unexpected fields."));
        }
        let Some((key_project, key_version)) =
            fields.get("key").and_then(Json::as_str).and_then(|key| key.rsplit_once(':'))
        else {
            return Err(format!("Encrypted value of {name} does not name a project key."));
        };
        let version = key_version
            .parse::<u64>()
            .ok()
            .filter(|_| key_version.bytes().all(|byte| byte.is_ascii_digit()) && !key_version.starts_with('0'))
            .ok_or_else(|| format!("Encrypted value of {name} does not name a project key version."))?;
        if key_project != project {
            return Err(format!(
                "Encrypted value of {name} names project key {key_project}:{key_version}, but is stored in project {project}."
            ));
        }
        let key = self.project_key(&project, version).await?;
        if key.len() != 32 {
            return Err("Project key is not 32 bytes.".to_owned());
        }
        let text = |field: &str| fields.get(field).and_then(Json::as_str);
        let open = || {
            let iv: [u8; IV] = hex::decode(text("iv")?).ok()?.try_into().ok()?;
            let tag: [u8; TAG] = hex::decode(text("tag")?).ok()?.try_into().ok()?;
            let mut plain = Zeroizing::new(STANDARD.decode(text("data")?).ok()?);
            Aes256Gcm::new_from_slice(&key)
                .ok()?
                .decrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut plain, Tag::from_slice(&tag))
                .ok()?;
            Some(plain)
        };
        open().ok_or_else(|| format!("Encrypted value of {name} does not open with project key {project}:{version}."))
    }

    /// `Project\Keys::current()`: the version a value of `project` encrypts with.
    async fn current_version(&self, database: &Database, project: &str) -> Result<u64, String> {
        let metadata = database.metadata();
        let recorded = |name: &str| metadata.iter().find(|(key, _)| key == name).map(|(_, value)| value);
        if recorded("projectSequence").map(to_text).as_deref() == Some(project)
            && let Some(version) =
                recorded("encryptionKeyVersion").map(to_text).and_then(|version| version.parse().ok())
            && version > 0
        {
            return Ok(version);
        }
        let platform = self.platform_db()?;
        let row = platform
            .skip_filters(
                None::<&[&str]>,
                platform.find_one(
                    "projects",
                    vec![Query::equal("$sequence", [project]), Query::select(["encryptionKeyVersion"])],
                ),
            )
            .await
            .map_err(|error| format!("Project {project} is not readable: {error}"))?;
        if row.is_empty() {
            return Err(format!("Project {project} not found, refusing to encrypt."));
        }
        match u64::try_from(row.integer("encryptionKeyVersion")) {
            Ok(version) if version >= 1 => Ok(version),
            _ => Err(format!("Project {project} has no encryption key version, refusing to encrypt.")),
        }
    }

    async fn project_key(&self, project: &str, version: u64) -> Result<Zeroizing<Vec<u8>>, String> {
        encryption::unwrap_key(self.platform_db()?, self.masters, project, version).await
    }

    fn platform_db(&self) -> Result<&Database, String> {
        self.platform.as_ref().ok_or_else(|| "Project keys are not readable: no platform database.".to_owned())
    }
}

/// `Owner::isDedicated()`: a dedicated database, which keeps the server key.
fn dedicated(database: &Database) -> bool {
    !database.shared_tables() && database.namespace().is_empty()
}

/// `Owner::getProject()` for a project database: shared tables belong to the tenant, own tables to
/// the project of their `_<internal id>` namespace.
fn owner(database: &Database, collection: &str) -> Result<String, String> {
    let project = if database.shared_tables() {
        to_text(&database.tenant())
    } else if let Some(project) = database.namespace().strip_prefix('_') {
        project.to_owned()
    } else {
        String::new()
    };
    if project.is_empty() {
        Err(format!("No owning project for encrypted values of collection '{collection}'."))
    } else {
        Ok(project)
    }
}

fn refused(message: String) -> utopia_database::Error {
    utopia_database::Error::new(Kind::Database, message)
}

#[async_trait]
impl Filter for Encrypt {
    async fn encode(
        &self,
        value: Value,
        _: &Document,
        database: &Database,
        _: &str,
        collection: &str,
    ) -> utopia_database::Result<Value> {
        let plain = Zeroizing::new(to_text(&value));
        let stored = if dedicated(database) {
            self.seal(plain.as_bytes())
        } else {
            self.seal_for_project(plain.as_bytes(), database, collection).await
        };
        stored.map(|stored| Value::from(stored.as_str())).map_err(refused)
    }

    async fn decode(
        &self,
        value: Value,
        _: &Document,
        database: &Database,
        attribute: &str,
        collection: &str,
    ) -> utopia_database::Result<Value> {
        if matches!(value, Value::Null) {
            return Ok(Value::Null);
        }
        let stored = to_text(&value);
        if let Ok(Json::Object(fields)) = serde_json::from_str::<Json>(&stored)
            && fields.contains_key("key")
        {
            let plain = self.open_for_project(&fields, database, collection, attribute).await.map_err(refused)?;
            return Ok(Value::from(String::from_utf8_lossy(&plain).as_ref()));
        }
        Ok(match self.open(&stored).map_err(refused)? {
            Some(plain) => Value::from(String::from_utf8_lossy(&plain).as_ref()),
            None => Value::Bool(false),
        })
    }

    /// The worker's cache entries are its own: it registers none of the API's other filters, and a
    /// cache key carries them all.
    fn signature(&self) -> String {
        "worker-videos::protection::Encrypt::encode:worker-videos::protection::Encrypt::decode".to_owned()
    }
}

fn random(bytes: usize) -> Zeroizing<String> {
    let bytes = Zeroizing::new(utopia_auth::random_bytes(bytes));
    Zeroizing::new(hex::encode(&*bytes))
}

impl Job<'_> {
    /// What a rendition asking for `encryption` is encrypted with; nothing for one that asks for
    /// none. `scheme` is the one its output can carry.
    pub async fn protection(
        &self,
        video: &Document,
        encryption: &str,
        output: &str,
        scheme: Option<Scheme>,
    ) -> Result<Option<Protection>> {
        self.set("protection.scheme", encryption);
        if encryption.is_empty() {
            return Ok(None);
        }
        // The API decides; this only refuses to encrypt as something no licence would then fit.
        let Some(scheme) = scheme.filter(|scheme| scheme.name() == encryption) else {
            let packages = scheme.map_or("nothing encrypted", Scheme::name);
            return Err(Error::other(format!(
                "Rendition asks for {encryption} on {output}, which packages {packages}"
            )));
        };
        let protection = Protection::new(scheme, self.key(video, scheme).await?).map_err(Error::Video)?;
        let systems: Vec<&str> = protection.signalled().iter().map(|system| system.name()).collect();
        self.set("protection.systems", systems.join(","));
        Ok(Some(protection))
    }

    /// The video's content key for `scheme`, made the first time a rendition needs it. Two renditions
    /// that race to make it both insert, and the one that loses reads the key that won.
    async fn key(&self, video: &Document, scheme: Scheme) -> Result<Key> {
        let find = || {
            let queries = vec![
                Query::equal("videoInternalId", [video.internal_id().as_str()]),
                Query::equal("scheme", [scheme.name()]),
            ];
            self.db.find_one("videosDrmKeys", queries)
        };
        let mut row = find().await?;
        if row.is_empty() {
            // FairPlay hands a device the IV with the key, so cbcs has one for all samples. cenc
            // draws one for each sample.
            let iv = if scheme == Scheme::Cbcs { random(16) } else { Zeroizing::new(String::new()) };
            let (kid, value) = (random(16), random(16));
            let key = document::of([
                ("$id", id::unique()?.as_str().into()),
                ("videoId", video.id().into()),
                ("videoInternalId", video.internal_id().as_str().into()),
                ("scheme", scheme.name().into()),
                ("kid", kid.as_str().into()),
                ("value", value.as_str().into()),
                ("iv", iv.as_str().into()),
            ])?;
            row = match self.db.create_document("videosDrmKeys", key).await {
                Ok(row) => row,
                Err(error) if error.is_a(Kind::Duplicate) => find().await?,
                Err(error) => return Err(error.into()),
            };
        }
        // A key that no longer opens, because the secret it was stored under is gone, fails the
        // encode: nothing a licence could open would come of it.
        let value = Zeroizing::new(row.text("value"));
        let iv = row.text("iv");
        Key::new(&row.text("kid"), &value, Some(iv.as_str()).filter(|iv| !iv.is_empty()))
            .map_err(|_| Error::other(format!("The content key of video {} could not be read", video.id())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masters(version: &str) -> String {
        match version {
            "1" => "a master key longer than sixteen bytes".to_owned(),
            "2" => "short".to_owned(),
            _ => String::new(),
        }
    }

    #[test]
    fn a_value_opens_with_the_key_of_its_version_only() {
        let first = Encrypt::new(masters, "");
        let stored = first.seal(b"00112233445566778899aabbccddeeff").unwrap();
        let fields: Json = serde_json::from_str(&stored).unwrap();
        let names: Vec<&String> = fields.as_object().unwrap().keys().collect();
        assert_eq!(names, ["data", "method", "iv", "tag", "version"]);
        assert_eq!((&fields["method"], &fields["version"]), (&json!("aes-128-gcm"), &json!("1")));
        assert!(!stored.contains("00112233445566778899aabbccddeeff"));

        let open = |filter: &Encrypt, stored: &str| filter.open(stored).unwrap().map(|plain| plain.to_vec());
        assert_eq!(open(&first, &stored), Some(b"00112233445566778899aabbccddeeff".to_vec()));
        // The key is found by the version the value names, whatever is current now.
        let second = Encrypt::new(masters, "2");
        assert_eq!(open(&second, &stored), Some(b"00112233445566778899aabbccddeeff".to_vec()));
        assert_eq!(open(&first, &second.seal(b"again").unwrap()), Some(b"again".to_vec()));

        for broken in [
            stored.replace("\"version\":\"1\"", "\"version\":\"2\""),
            stored.replace("\"version\":\"1\"", "\"version\":\"3\""),
            stored.replace("aes-128-gcm", "aes-256-gcm"),
            stored.replace("\"tag\":\"", "\"tag\":\"00"),
            "not json".to_owned(),
        ] {
            assert_eq!(open(&first, &broken), None, "{broken}");
        }
        let project = stored.replace("\"method\"", "\"key\":\"7:1\",\"method\"");
        assert_eq!(first.open(&project).unwrap(), None);
        assert!(Encrypt::new(masters, "3").seal(b"x").unwrap_err().contains("_APP_OPENSSL_KEY_V3 is not configured"));
    }

    /// A value PHP sealed: `openssl_encrypt('hello', 'aes-128-gcm', $key, 0, $iv, $tag)` under the
    /// first master, which OpenSSL cuts to sixteen bytes.
    #[test]
    fn a_value_php_wrote_is_read() {
        use aes_gcm::aead::Aead as _;
        let cipher = Aes128Gcm::new(b"a master key lon".into());
        let iv = [7; IV];
        let sealed = cipher.encrypt(Nonce::from_slice(&iv), b"hello".as_slice()).unwrap();
        let (data, tag) = sealed.split_at(sealed.len() - TAG);
        let stored = json!({
            "data": STANDARD.encode(data), "method": "aes-128-gcm", "iv": hex::encode(iv), "tag": hex::encode(tag),
            "version": 1,
        });
        let plain = Encrypt::new(masters, "1").open(&stored.to_string()).unwrap().unwrap();
        assert_eq!(plain.as_slice(), b"hello");
    }
}
