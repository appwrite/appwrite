//! Signing keys: PEM keys read inline or from a `file://` path, RSA key
//! pair generation, and pure-Rust RSA / P-256 signing and verification.
//!
//! PHP: keys as PHP's OpenSSL functions read and write them, with the same
//! key types and formats.

use std::borrow::Cow;

use p256::ecdsa::signature::Signer as _;
use php_std::encoding::base64_decode;
use rsa::pkcs1::{self, DecodeRsaPrivateKey, DecodeRsaPublicKey};
use rsa::pkcs8::der::Decode as _;
use rsa::pkcs8::spki::SubjectPublicKeyInfoRef;
use rsa::pkcs8::{
    DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding, ObjectIdentifier,
    PrivateKeyInfoRef,
};
use rsa::traits::PublicKeyParts;

use crate::Error;

/// An RSA public key.
pub(crate) type RsaPublicKey = rsa::PublicKey;
/// An RSA private key.
type RsaPrivateKey = rsa::PrivateKey;

/// A PEM-encoded RSA key pair, for an [`Asymmetric`](super::Asymmetric) issuer.
///
/// PHP: the pair `Issuers\Asymmetric::generateKeyPair()` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPair {
    /// The private key, as PKCS#8 `PRIVATE KEY` PEM.
    pub private_key: String,
    /// The public key, as SubjectPublicKeyInfo `PUBLIC KEY` PEM.
    pub public_key: String,
}

/// A fresh RSA key pair of `bits` bits.
///
/// Fails with [`Error::Exception`] below 1024 bits or when generation fails.
///
/// PHP: `Asymmetric::generateKeyPair($bits)`.
pub fn generate_key_pair(bits: i64) -> Result<KeyPair, Error> {
    let failed = || Error::Exception("Unable to generate an RSA key pair".into());
    let bits = usize::try_from(bits).ok().filter(|b| *b >= RsaPublicKey::MIN_SIZE).ok_or_else(failed)?;
    let mut rng = rand::rng();
    let key = RsaPrivateKey::new(&mut rng, bits).map_err(|_| failed())?;
    let private_key = key
        .to_pkcs8_pem(LineEnding::LF)
        .map(|p| p.to_string())
        .map_err(|_| Error::Exception("Unable to export the private key".into()))?;
    let public_key = key
        .to_public_key()
        .to_public_key_pem(LineEnding::LF)
        .map_err(|_| Error::Exception("Unable to export the public key".into()))?;
    Ok(KeyPair { private_key, public_key })
}

/// The PEM blocks of `input` as OpenSSL's PEM reader sees them: a
/// `-----BEGIN <label>-----` line, base64 lines, a `-----END ` line. A block
/// whose body is not plain base64 (encrypted keys carry headers) has no DER.
fn pem_blocks(input: &[u8]) -> Vec<(&[u8], Option<Vec<u8>>)> {
    let mut lines = input.split(|b| *b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l));
    let mut blocks = Vec::new();
    while let Some(line) = lines.next() {
        let Some(label) = line.strip_prefix(b"-----BEGIN ").and_then(|l| l.strip_suffix(b"-----")) else {
            continue;
        };
        let mut body = Vec::new();
        let mut valid = true;
        let mut ended = false;
        for line in lines.by_ref() {
            if line.starts_with(b"-----END ") {
                ended = line == [b"-----END ", label, b"-----"].concat().as_slice();
                break;
            }
            if !line.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=')) {
                valid = false;
            }
            body.extend_from_slice(line);
        }
        let der = (valid && ended).then(|| base64_decode(&body, true)).flatten().filter(|d| !d.is_empty());
        blocks.push((label, der));
    }
    blocks
}

/// One DER element: its tag, its contents and what follows it.
fn der_element(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (len, rest) = if first & 0x80 == 0 {
        (usize::from(first), rest)
    } else {
        let n = usize::from(first & 0x7f);
        if n == 0 || n > 4 || rest.len() < n {
            return None;
        }
        (rest[..n].iter().fold(0usize, |acc, b| (acc << 8) | usize::from(*b)), &rest[n..])
    };
    (rest.len() >= len).then(|| (tag, &rest[..len], &rest[len..]))
}

/// The SubjectPublicKeyInfo (DER) of an X.509 certificate.
fn certificate_spki(der: &[u8]) -> Option<&[u8]> {
    let (0x30, certificate, _) = der_element(der)? else {
        return None;
    };
    let (0x30, tbs, _) = der_element(certificate)? else {
        return None;
    };
    let mut rest = tbs;
    // [0] version (optional), serial, signature algorithm, issuer, validity, subject.
    let (tag, _, after) = der_element(rest)?;
    if tag == 0xa0 {
        rest = after;
    }
    for _ in 0..5 {
        rest = der_element(rest)?.2;
    }
    let (0x30, _, after) = der_element(rest)? else {
        return None;
    };
    Some(&rest[..rest.len() - after.len()])
}

/// A public key `openssl_pkey_get_public()` accepts.
pub(crate) enum Public {
    Rsa(RsaPublicKey),
    /// A key of another type (EC, Ed25519, ...).
    Other,
}

fn spki_key(der: &[u8]) -> Option<Public> {
    let spki = SubjectPublicKeyInfoRef::from_der(der).ok()?;
    if spki.algorithm.oid == pkcs1::ALGORITHM_OID {
        return RsaPublicKey::from_public_key_der(der).ok().map(Public::Rsa);
    }
    (!spki.subject_public_key.raw_bytes().is_empty()).then_some(Public::Other)
}

/// The key material a key argument names: the contents of the file a
/// `file://` argument points to (`None` when it cannot be read, where PHP
/// returns `false`), else the argument itself. `function` and `parameter`
/// name PHP's argument for the error a path with a NUL byte raises.
fn key_source<'a>(key: &'a [u8], function: &str, parameter: &str) -> Result<Option<Cow<'a, [u8]>>, Error> {
    // PHP reads a file only when something follows the scheme.
    let Some(path) = key.strip_prefix(b"file://").filter(|p| !p.is_empty()) else {
        return Ok(Some(Cow::Borrowed(key)));
    };
    if path.contains(&0) {
        return Err(Error::Value(format!("{function}(): Argument #1 (${parameter}) must not contain any null bytes")));
    }
    Ok(php_std::path::file_get_contents(path).map(Cow::Owned))
}

/// `openssl_pkey_get_public($key)`: the key of the first PEM certificate,
/// else of the first PEM public key (SubjectPublicKeyInfo or PKCS#1), in
/// `key` or in the file a `file://` key names; `Ok(None)` where PHP returns
/// `false`, and `\ValueError` for a path with a NUL byte.
pub(crate) fn public_key(key: &[u8]) -> Result<Option<Public>, Error> {
    let Some(pem) = key_source(key, "openssl_pkey_get_public", "public_key")? else {
        return Ok(None);
    };
    Ok(public_pem(&pem))
}

fn public_pem(pem: &[u8]) -> Option<Public> {
    let blocks = pem_blocks(pem);
    for (label, der) in &blocks {
        if (*label == b"CERTIFICATE" || *label == b"X509 CERTIFICATE")
            && let Some(der) = der
            && let Some(key) = certificate_spki(der).and_then(spki_key)
        {
            return Some(key);
        }
    }
    for (label, der) in &blocks {
        match (*label, der) {
            (b"PUBLIC KEY", Some(der)) => return spki_key(der),
            (b"RSA PUBLIC KEY", Some(der)) => {
                return RsaPublicKey::from_pkcs1_der(der).ok().map(Public::Rsa);
            }
            (b"PUBLIC KEY" | b"RSA PUBLIC KEY", None) => return None,
            _ => {}
        }
    }
    None
}

/// A private key `openssl_pkey_get_private()` accepts: RSA, EC P-256, or
/// another valid PKCS#8 private key whose signing capability is checked at
/// signing time, as PHP's `openssl_sign()` does.
pub(crate) enum Private {
    Rsa(RsaPrivateKey),
    P256(p256::ecdsa::SigningKey),
    /// A valid PKCS#8 private key of another type (e.g. Ed25519, X25519):
    /// accepted when parsing, rejected when signing.
    Unsupported,
}

/// `openssl_pkey_get_private($key)`: the first PKCS#8, PKCS#1 RSA, or SEC1 EC
/// private key in `key` or in the file a `file://` key names;
/// `Ok(None)` where PHP returns `false` (encrypted keys need a passphrase),
/// and `\ValueError` for a path with a NUL byte.
pub(crate) fn private_key(key: &[u8]) -> Result<Option<Private>, Error> {
    let Some(pem) = key_source(key, "openssl_pkey_get_private", "private_key")? else {
        return Ok(None);
    };
    Ok(private_pem(&pem))
}

fn private_pem(pem: &[u8]) -> Option<Private> {
    for (label, der) in pem_blocks(pem) {
        let Some(der) = der else {
            if matches!(
                label,
                b"PRIVATE KEY" | b"RSA PRIVATE KEY" | b"EC PRIVATE KEY" | b"DSA PRIVATE KEY" | b"ENCRYPTED PRIVATE KEY"
            ) {
                return None;
            }
            continue;
        };
        return match label {
            b"PRIVATE KEY" => parse_pkcs8_private_key(&der),
            b"RSA PRIVATE KEY" => RsaPrivateKey::from_pkcs1_der(&der).ok().map(Private::Rsa),
            b"EC PRIVATE KEY" => {
                p256::SecretKey::from_sec1_der(&der).ok().map(|sk| Private::P256(p256::ecdsa::SigningKey::from(&sk)))
            }
            b"DSA PRIVATE KEY" | b"ENCRYPTED PRIVATE KEY" => None,
            _ => continue,
        };
    }
    None
}

const EC_PUBLIC_KEY_OID: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");
const P256_OID: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.3.1.7");

fn parse_pkcs8_private_key(der: &[u8]) -> Option<Private> {
    let info = PrivateKeyInfoRef::from_der(der).ok()?;
    if info.algorithm.oid == pkcs1::ALGORITHM_OID {
        return RsaPrivateKey::from_pkcs8_der(der).ok().map(Private::Rsa);
    }
    if info.algorithm.oid == EC_PUBLIC_KEY_OID && info.algorithm.parameters_oid().ok() == Some(P256_OID) {
        return p256::ecdsa::SigningKey::from_pkcs8_der(der).ok().map(Private::P256);
    }
    (!info.private_key.as_bytes().is_empty()).then_some(Private::Unsupported)
}

/// The raw parameters of an RSA key, as published in a JWK.
///
/// PHP: the parameters `openssl_pkey_get_details()['rsa']` reports.
pub struct Rsa;

impl Rsa {
    /// The big-endian modulus `n`, without leading zeros.
    pub fn modulus(key: &impl PublicKeyParts) -> Vec<u8> {
        key.n().as_ref().to_be_bytes_trimmed_vartime().into_vec()
    }

    /// The big-endian public exponent `e`, without leading zeros.
    pub fn exponent(key: &impl PublicKeyParts) -> Vec<u8> {
        key.e().to_be_bytes_trimmed_vartime().into_vec()
    }
}

/// `openssl_sign($input, $signature, $key, OPENSSL_ALGO_SHA256)`: SHA-256
/// with the key's own scheme (RSASSA-PKCS1-v1_5 for RSA, DER ECDSA for P-256);
/// keys that cannot sign a SHA-256 digest fail like PHP's `false`.
pub(crate) fn sign(key: Private, input: &[u8]) -> Result<Vec<u8>, Error> {
    match key {
        Private::Rsa(k) => {
            k.pkcs1v15_sign::<rsa::sha2::Sha256>(input).map_err(|_| Error::Exception("Unable to sign the token".into()))
        }
        Private::P256(k) => {
            let sig: p256::ecdsa::DerSignature = k.sign(input);
            Ok(sig.as_bytes().to_vec())
        }
        Private::Unsupported => Err(Error::Exception("Unable to sign the token".into())),
    }
}

/// `openssl_verify(...) === 1`.
pub(crate) fn verify(key: RsaPublicKey, input: &[u8], signature: &[u8]) -> bool {
    key.pkcs1v15_verify::<rsa::sha2::Sha256>(input, signature).is_ok()
}

#[cfg(test)]
mod tests {
    use p256::ecdsa::signature::Verifier as _;
    use p256::pkcs8::{EncodePrivateKey as _, EncodePublicKey as _};
    use php_std::{Array, Value};
    use rsa::pkcs1::{EncodeRsaPrivateKey as _, EncodeRsaPublicKey as _};
    use rsa::pkcs8::{DecodePrivateKey as _, LineEnding};

    use super::{Private, Public, Rsa, RsaPrivateKey, generate_key_pair, private_key, public_key, sign, verify};
    use crate::Error;
    use crate::jwt::{AccessToken, Asymmetric, Rs256, Verifier};

    #[test]
    fn generate_rejects_small_key_sizes() {
        assert_eq!(generate_key_pair(512), Err(Error::Exception("Unable to generate an RSA key pair".into())));
        assert_eq!(generate_key_pair(0), Err(Error::Exception("Unable to generate an RSA key pair".into())));
        assert_eq!(generate_key_pair(-2048), Err(Error::Exception("Unable to generate an RSA key pair".into())));
    }

    #[test]
    fn rsa_generate_sign_verify_and_jwk_roundtrip() {
        let pair = generate_key_pair(1024).unwrap();
        assert!(pair.private_key.starts_with("-----BEGIN PRIVATE KEY-----\n"));
        assert!(pair.public_key.starts_with("-----BEGIN PUBLIC KEY-----\n"));

        let issuer = AccessToken(
            Asymmetric::new(pair.private_key.as_bytes(), pair.public_key.as_bytes(), b"https://issuer.test", None)
                .unwrap(),
        );
        let audience = Array::from_list(vec!["https://api.test".into()]);
        let token =
            issuer.issue(b"user-1", &audience, b"client-1", 1_000, 3_600, &[], None, &Array::new(), 1_000).unwrap();

        let rs256 = Rs256::new(pair.public_key.as_bytes()).unwrap();
        assert_eq!(rs256.key_id().unwrap().into_bytes(), issuer.0.key_id().unwrap());
        let verifier = Verifier::new(rs256, Some(b"https://issuer.test"), None, Some(b"at+jwt"), false, 0).unwrap();
        let claims = verifier.verify(token.as_bytes(), 1_100).unwrap();
        assert_eq!(claims.get_str("sub"), Some(&Value::from("user-1")));

        // PKCS#1 PEM variants also parse and verify the same signature.
        let parsed = RsaPrivateKey::from_pkcs8_pem(&pair.private_key).unwrap();
        let pkcs1_priv = parsed.to_pkcs1_pem(LineEnding::LF).unwrap();
        let pkcs1_pub = parsed.to_public_key().to_pkcs1_pem(LineEnding::LF).unwrap();

        let priv_key = private_key(pkcs1_priv.as_bytes()).unwrap().unwrap();
        let sig = sign(priv_key, b"payload").unwrap();
        let Some(Public::Rsa(pub_key)) = public_key(pkcs1_pub.as_bytes()).unwrap() else {
            panic!("expected PKCS#1 RSA public key");
        };
        assert_ne!(Rsa::modulus(&pub_key)[0], 0);
        assert_eq!(Rsa::exponent(&pub_key), vec![1, 0, 1]);
        assert!(verify(pub_key.clone(), b"payload", &sig));
        assert!(!verify(pub_key, b"tampered", &sig));
    }

    #[test]
    fn p256_public_is_other_and_private_signs_der_ecdsa() {
        let secret = p256::SecretKey::from_slice(&[7u8; 32]).unwrap();
        let pkcs8_pem = secret.to_pkcs8_pem(LineEnding::LF).unwrap();
        let sec1_der = secret.to_sec1_der().unwrap();
        let sec1_pem = format!(
            "-----BEGIN EC PRIVATE KEY-----\n{}\n-----END EC PRIVATE KEY-----\n",
            php_std::encoding::base64_encode(&sec1_der)
        );
        let spki_pem = secret.public_key().to_public_key_pem(LineEnding::LF).unwrap();

        assert!(matches!(public_key(spki_pem.as_bytes()).unwrap(), Some(Public::Other)));

        let verifying = p256::ecdsa::VerifyingKey::from(&secret.public_key());
        for pem in [pkcs8_pem.as_bytes(), sec1_pem.as_bytes()] {
            let key = private_key(pem).unwrap().unwrap();
            assert!(matches!(key, Private::P256(_)));
            let sig_bytes = sign(key, b"ecdsa-message").unwrap();
            let der_sig = p256::ecdsa::DerSignature::try_from(sig_bytes.as_slice()).unwrap();
            assert!(verifying.verify(b"ecdsa-message", &der_sig).is_ok());
        }
    }

    #[test]
    fn ed25519_pkcs8_parses_as_unsupported_and_fails_at_sign() {
        // RFC 8410 sample Ed25519 PKCS#8 private key.
        let ed25519_pem = concat!(
            "-----BEGIN PRIVATE KEY-----\n",
            "MC4CAQAwBQYDK2VwBCIEINTuctv5EIlhKYiULf36M8vX9fJ2+4yW2N2u8w7a8r5T\n",
            "-----END PRIVATE KEY-----\n"
        );
        let key = private_key(ed25519_pem.as_bytes()).unwrap().unwrap();
        assert!(matches!(key, Private::Unsupported));
        assert_eq!(sign(key, b"msg"), Err(Error::Exception("Unable to sign the token".into())));
    }
}
