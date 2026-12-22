//! Pure-sync post-upload file transformations (metadata stripping, compression, encryption).
//!
//! Kept synchronous so the async upload handler can offload the whole pipeline onto
//! `utopia_async::spawn_blocking` in a single thread hop.

use bytes::Bytes;
use utopia_compression::{Algorithm, Gzip, Zstd};
use utopia_storage::Cipher;

use appwrite_core::{Error, Result};

use super::metadata::md5_hex;
use crate::http::buckets::files::contents::storage_error;

/// Result of transforming an uploaded file's bytes before writing them back to storage.
pub(crate) struct FinalizedBytes {
    /// Final bytes to persist on the storage device.
    pub(crate) data: Vec<u8>,
    /// Updated original size and MD5 signature when metadata stripping succeeded.
    pub(crate) stripped: Option<(i64, String)>,
}

/// Runs decryption (when already encrypted), optional image metadata stripping,
/// optional compression (`zstd` / `gzip`), and optional re-encryption.
pub(crate) fn finalize_bytes(
    stored: Bytes,
    initial_cipher: Option<Cipher>,
    final_cipher: Option<Cipher>,
    strip: bool,
    algorithm: &str,
    path: &str,
) -> Result<FinalizedBytes> {
    let mut data = match initial_cipher {
        Some(c) => c.decrypt(&stored, 0, true).map_err(storage_error)?,
        None => stored.to_vec(),
    };

    let mut stripped_info = None;
    if strip {
        match utopia_image::strip_metadata(&data) {
            Ok(stripped) => {
                stripped_info = Some((stripped.len() as i64, md5_hex(&stripped)));
                data = stripped;
            }
            Err(e) => {
                tracing::warn!(path, error = %e, "Image metadata was not removed");
            }
        }
    }

    data = match algorithm {
        "none" => data,
        "zstd" => Zstd::new().compress(&data).map_err(|e| Error::internal(e.to_string()))?,
        _ => Gzip::new().compress(&data).map_err(|e| Error::internal(e.to_string()))?,
    };

    if let Some(c) = final_cipher {
        data = c.encrypt(&data, 0, true).map_err(storage_error)?;
    }

    Ok(FinalizedBytes { data, stripped: stripped_info })
}
