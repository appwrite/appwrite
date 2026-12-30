//! File encryption envelopes (segmented AES-256-GCM) and legacy AES-128-GCM decryption.

use serde_json::Value as Json;
use utopia_database::Document;
use utopia_storage::Cipher;

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project_keys;
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use crate::schema::file as file_attr;

/// Owned key material needed to decrypt a whole stored file on a blocking thread.
pub(crate) enum WholeCipher {
    /// Segmented AES-256-GCM (`utopia_storage::Cipher`).
    Segmented(Cipher),
    /// Legacy single-blob AES-128-GCM written before segmented encryption.
    Legacy { key: String, iv: Vec<u8>, tag: Vec<u8>, file_id: String },
}

impl WholeCipher {
    /// Decrypts a whole stored file buffer. Pure sync so callers can run it inside
    /// `utopia_async::spawn_blocking`.
    pub(crate) fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        match self {
            Self::Segmented(cipher) => Ok(cipher.decrypt(data, 0, true)?),
            Self::Legacy { key, iv, tag, file_id } => appwrite_core::crypto::open_encoded(key, data, iv, tag)
                .ok_or_else(|| {
                    Error::with_message(ErrorType::GeneralServerError, format!("Failed to decrypt file {file_id}"))
                }),
        }
    }
}

/// `EncryptionKey::get($version)`: `_APP_OPENSSL_KEY_V<version>`, empty when unset.
pub(crate) fn master(context: &Context, version: &str) -> String {
    if version == "1" {
        return context.state.config.openssl_key_v1.clone();
    }
    appwrite_core::crypto::env_key(version).unwrap_or_default()
}

/// `Encryption::create()`: a new file key's envelope, wrapped with the project's current key and refused
/// when the project has none. Only the console's files keep the current master key.
pub(crate) async fn create_envelope(context: &Context) -> Result<Json> {
    if !context.project.is_console() {
        return project_keys::new_file_key(&context.platform_db()?, &context.project.sequence)
            .await
            .map_err(|message| Error::with_message(ErrorType::GeneralServerError, message));
    }
    let version = appwrite_core::crypto::key_version();
    let key = master(context, &version);
    if key.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("Encryption key is not configured. Please configure _APP_OPENSSL_KEY_V{version} in .env file."),
        ));
    }
    let wrapped = Cipher::generate().wrap(key.as_bytes())?;
    Ok(serde_json::json!({
        "key": php_std::encoding::base64_encode(&wrapped),
        "version": version,
    }))
}

/// Unwraps a stored `metadata.encryption` envelope (`{"key": <base64>, "version": <master key version>}`).
fn unwrap_envelope(context: &Context, envelope: &Json) -> Result<Cipher> {
    let text = |field: &str| match envelope.get(field) {
        Some(Json::String(s)) => s.clone(),
        Some(Json::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let version = text("version");
    let key = master(context, &version);
    let wrapped = php_std::encoding::base64_decode(text("key").as_bytes(), true);
    if let Some(wrapped) = wrapped
        && !key.is_empty()
        && let Ok(cipher) = Cipher::unwrap(&wrapped, key.as_bytes())
    {
        return Ok(cipher);
    }
    Err(Error::with_message(
        ErrorType::GeneralServerError,
        format!("Unable to unwrap the file key. Please check _APP_OPENSSL_KEY_V{version} in .env file."),
    ))
}

/// `metadata.encryption`: the file's wrapped key, when it has one.
pub(crate) fn envelope(file: &Document) -> Option<Json> {
    let metadata = match file.json(file_attr::METADATA) {
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap_or_default(),
        Some(json) => json,
        None => Json::Null,
    };
    metadata.get("encryption").filter(|envelope| !envelope.is_null()).cloned()
}

/// `Encryption::open()`: a file's segmented encryption key, from `metadata.encryption`.
pub(crate) async fn open_file(context: &Context, file: &Document) -> Result<Cipher> {
    let Some(envelope) = envelope(file) else {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("File {} has no encryption key", file.id()),
        ));
    };
    open_envelope(context, file.id(), &envelope).await
}

/// `Encryption::cipher()`: the key of file `file_id`, unwrapped from its stored `envelope`. One with a
/// `projectKey`, null included, opens only with a key of the project the file belongs to; any other is wrapped
/// by a master key.
pub(crate) async fn open_envelope(context: &Context, file_id: &str, envelope: &Json) -> Result<Cipher> {
    let Some(fields) = envelope.as_object().filter(|fields| fields.contains_key("projectKey")) else {
        return unwrap_envelope(context, envelope);
    };
    let platform = context.platform_db()?;
    let key = project_keys::file_key(&platform, fields, &context.project.sequence, file_id)
        .await
        .map_err(|message| Error::with_message(ErrorType::GeneralServerError, message))?;
    Ok(Cipher::new(&key)?)
}

/// Resolves the [`WholeCipher`] needed to decrypt `file` given its `openSSLCipher`.
pub(crate) async fn whole_cipher(context: &Context, file: &Document, cipher: &str) -> Result<WholeCipher> {
    if cipher == Cipher::NAME {
        return Ok(WholeCipher::Segmented(open_file(context, file).await?));
    }
    let failed = || Error::with_message(ErrorType::GeneralServerError, format!("Failed to decrypt file {}", file.id()));
    if cipher != "aes-128-gcm" {
        return Err(failed());
    }
    let key = master(context, &file.string_or_empty(file_attr::OPENSSL_VERSION));
    let iv = hex::decode(file.string_or_empty(file_attr::OPENSSL_IV)).map_err(|_| failed())?;
    let tag = hex::decode(file.string_or_empty(file_attr::OPENSSL_TAG)).map_err(|_| failed())?;
    Ok(WholeCipher::Legacy { key, iv, tag, file_id: file.id().to_owned() })
}
