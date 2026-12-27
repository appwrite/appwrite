//! The app JWTs GitHub (RS256) and Origin/Entire (EdDSA) authenticate with.

use php_std::Value;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs8::DecodePrivateKey;

use crate::error::{Error, Result};

/// `rtrim(strtr(base64_encode($data), '+/', '-_'), '=')`.
pub(crate) fn base64url(data: &[u8]) -> String {
    php_std::encoding::base64_encode(data).replace('+', "-").replace('/', "_").trim_end_matches('=').to_owned()
}

/// `base64_decode(strtr($data, '-_', '+/'), true)` after padding to a
/// multiple of four: `""` where PHP's strict decode fails (Origin's
/// `base64UrlDecode()` casts its `false` to a string).
pub(crate) fn base64url_decode(data: &[u8]) -> Vec<u8> {
    let mut padded = from_base64url(data);
    let remainder = padded.len() % 4;
    if remainder > 0 {
        padded.extend(std::iter::repeat_n(b'=', 4 - remainder));
    }
    php_std::encoding::base64_decode(&padded, true).unwrap_or_default()
}

/// `openssl_pkey_get_private($key)`: a PKCS#1 or PKCS#8 PEM RSA private key,
/// or the file a `file://` path names. `None` where PHP returns `false`.
pub(crate) fn private_key(key: &[u8]) -> Option<rsa::PrivateKey> {
    let pem = match key.strip_prefix(b"file://") {
        Some(path) => std::fs::read(String::from_utf8_lossy(path).as_ref()).ok()?,
        None => key.to_vec(),
    };
    let text = std::str::from_utf8(&pem).ok()?;
    rsa::PrivateKey::from_pkcs8_pem(text).or_else(|_| rsa::PrivateKey::from_pkcs1_pem(text)).ok()
}

/// adhocore/jwt's `JWT::encode()` with an RS256 key: header
/// `{"typ":"JWT","alg":"RS256"}`, the claims as `json_encode()` with
/// `JSON_UNESCAPED_SLASHES`, signed with RSASSA-PKCS1-v1_5 SHA-256.
pub(crate) fn rs256(key: &rsa::PrivateKey, claims: &Value) -> Result<String> {
    let header = base64url(br#"{"typ":"JWT","alg":"RS256"}"#);
    let json = php_std::json::encode(claims, php_std::json::Flags::UNESCAPED_SLASHES, 512).map_err(|e| {
        Error::Engine(php_std::EngineError::new("Ahc\\Jwt\\JWTException", format!("JSON failed: {}", e.message())))
    })?;
    let input = format!("{header}.{}", base64url(json.as_bytes()));
    let signature = key
        .pkcs1v15_sign::<rsa::sha2::Sha256>(input.as_bytes())
        .map_err(|e| Error::exception(format!("openssl_sign(): {e}"), 0))?;
    Ok(format!("{input}.{}", base64url(&signature)))
}

/// An Ed25519 key pair from its 32-byte seed.
fn ed25519_from_seed(seed: &[u8]) -> Option<aws_lc_rs::signature::Ed25519KeyPair> {
    aws_lc_rs::signature::Ed25519KeyPair::from_seed_unchecked(seed).ok()
}

/// `strtr($key, '-_', '+/')`.
fn from_base64url(data: &[u8]) -> Vec<u8> {
    data.iter()
        .map(|b| match b {
            b'-' => b'+',
            b'_' => b'/',
            other => *other,
        })
        .collect()
}

/// `preg_replace('/-----[A-Z ]+-----|\s+/', '', $pem)`: a PEM's base64 body.
fn pem_body(pem: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pem.len());
    let mut i = 0;
    while i < pem.len() {
        if pem[i..].starts_with(b"-----") {
            let run = pem[i + 5..].iter().take_while(|b| b.is_ascii_uppercase() || **b == b' ').count();
            if run > 0 && pem[i + 5 + run..].starts_with(b"-----") {
                i += 10 + run;
                continue;
            }
        }
        if !matches!(pem[i], b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r') {
            out.push(pem[i]);
        }
        i += 1;
    }
    out
}

/// The bytes of a configured key: the DER of a PEM, or base64 or base64url.
fn key_bytes(key: &[u8]) -> Option<Vec<u8>> {
    let key = php_std::string::trim(key, b" \t\n\r\0\x0B");
    let source = if crate::php::contains(key, b"-----BEGIN") { pem_body(key) } else { from_base64url(key) };
    php_std::encoding::base64_decode(&source, true)
}

/// The 32 bytes that follow `marker` in a DER key.
fn after<'a>(der: &'a [u8], marker: &[u8]) -> Option<&'a [u8]> {
    let start = der.windows(marker.len()).position(|w| w == marker)? + marker.len();
    der.get(start..start + 32)
}

/// The libsodium Ed25519 secret key a configured private key stands for: a PKCS#8 PEM, a base64
/// 32-byte seed or a base64 64-byte secret key. `provider` names whose key it is in an error.
pub(crate) fn ed25519_private_key(key: &str, provider: &str) -> Result<Vec<u8>> {
    let decoded = key_bytes(key.as_bytes())
        .ok_or_else(|| Error::exception(format!("Failed to decode the {provider} private key."), 0))?;
    if decoded.len() == 64 {
        return Ok(decoded);
    }
    let seed = if decoded.len() == 32 { Some(decoded.as_slice()) } else { after(&decoded, b"\x04\x22\x04\x20") };
    seed.and_then(ed25519_secret_key)
        .ok_or_else(|| Error::exception(format!("The {provider} private key is not an Ed25519 key."), 0))
}

/// The raw Ed25519 public key a verification key stands for: an SPKI PEM, or base64 or base64url
/// raw bytes.
pub(crate) fn ed25519_public_key(key: &[u8]) -> Option<Vec<u8>> {
    let decoded = key_bytes(key)?;
    if decoded.len() == 32 {
        return Some(decoded);
    }
    after(&decoded, b"\x03\x21\x00").map(<[u8]>::to_vec)
}

/// `sodium_crypto_sign_detached($message, $secretKey)` with a 64-byte
/// libsodium secret key (seed then public key).
pub(crate) fn ed25519_sign(secret_key: &[u8], message: &[u8]) -> Option<Vec<u8>> {
    let (seed, public_key) = secret_key.split_at_checked(32)?;
    let pair = aws_lc_rs::signature::Ed25519KeyPair::from_seed_and_public_key(seed, public_key).ok()?;
    Some(pair.sign(message).as_ref().to_vec())
}

/// `sodium_crypto_sign_verify_detached($signature, $message, $publicKey)`.
pub(crate) fn ed25519_verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    aws_lc_rs::signature::UnparsedPublicKey::new(&aws_lc_rs::signature::ED25519, public_key)
        .verify(message, signature)
        .is_ok()
}

/// `sodium_crypto_sign_secretkey(sodium_crypto_sign_seed_keypair($seed))`:
/// the seed followed by its public key.
fn ed25519_secret_key(seed: &[u8]) -> Option<Vec<u8>> {
    use aws_lc_rs::signature::KeyPair as _;
    let pair = ed25519_from_seed(seed)?;
    let mut secret = seed.to_vec();
    secret.extend_from_slice(pair.public_key().as_ref());
    Some(secret)
}
