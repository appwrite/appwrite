//! File encryption envelopes (segmented AES-256-GCM) and legacy AES-128-GCM decryption.

use serde_json::Value as Json;
use utopia_database::Document;
use utopia_storage::Cipher;

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::database::project_keys;
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::buckets::files::contents::storage_error;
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
            Self::Segmented(cipher) => cipher.decrypt(data, 0, true).map_err(storage_error),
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

/// Generates a fresh per-file key and wraps it under the current master key version.
pub(crate) fn create_envelope(context: &Context) -> Result<Json> {
    let version = appwrite_core::crypto::key_version();
    let key = master(context, &version);
    if key.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("Encryption key is not configured. Please configure _APP_OPENSSL_KEY_V{version} in .env file."),
        ));
    }
    let wrapped = Cipher::generate().wrap(key.as_bytes()).map_err(storage_error)?;
    Ok(serde_json::json!({
        "key": php_std::encoding::base64_encode(&wrapped),
        "version": version,
    }))
}

/// Unwraps a stored `metadata.encryption` envelope (`{"key": <base64>, "version": <master key version>}`).
pub(crate) fn unwrap_envelope(context: &Context, envelope: &Json) -> Result<Cipher> {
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

/// `Encryption::open()`: a file's segmented encryption key, from `metadata.encryption`. `bucket` is the
/// bucket the file was read from.
pub(crate) async fn open_file(context: &Context, bucket: &Document, file: &Document) -> Result<Cipher> {
    let Some(envelope) = envelope(file) else {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("File {} has no encryption key", file.id()),
        ));
    };
    open_envelope(context, bucket, file.id(), &envelope).await
}

/// `Encryption::cipher()`: the key of file `file_id` of `bucket`, unwrapped from its stored `envelope`. One
/// with a `projectKey`, null included, is wrapped by a project key, and only opens in the project, bucket and
/// file it was wrapped for; any other is wrapped by a master key.
pub(crate) async fn open_envelope(
    context: &Context,
    bucket: &Document,
    file_id: &str,
    envelope: &Json,
) -> Result<Cipher> {
    if envelope.get("projectKey").is_none() {
        return unwrap_envelope(context, envelope);
    }
    let fields = envelope.as_object().cloned().unwrap_or_default();
    let platform = context.platform_db()?;
    let key = project_keys::file_key(&platform, &fields, &context.project.sequence, &sequence_text(bucket), file_id)
        .await
        .map_err(|message| Error::with_message(ErrorType::GeneralServerError, message))?;
    Cipher::new(&key).map_err(storage_error)
}

/// Resolves the [`WholeCipher`] needed to decrypt `file`, read from `bucket`, given its `openSSLCipher`.
pub(crate) async fn whole_cipher(
    context: &Context,
    bucket: &Document,
    file: &Document,
    cipher: &str,
) -> Result<WholeCipher> {
    if cipher == Cipher::NAME {
        return Ok(WholeCipher::Segmented(open_file(context, bucket, file).await?));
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
