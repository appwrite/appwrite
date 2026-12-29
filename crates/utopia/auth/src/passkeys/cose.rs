//! Passkey public keys in COSE form (RFC 9052/9053), and the signature
//! algorithms ceremonies accept: ML-DSA, ES256 and RS256.
//!
//! PHP: COSE keys as web-auth/cose-lib reads them from a normalized CBOR
//! map, with cose-lib's checks and messages.

use aws_lc_rs::signature::{
    KeyPair as _, ML_DSA_44, ML_DSA_44_SIGNING, ML_DSA_65, ML_DSA_65_SIGNING, ML_DSA_87, ML_DSA_87_SIGNING,
    PqdsaKeyPair, VerificationAlgorithm as _,
};
use php_std::types::KeyRef;
use php_std::{Array, ArrayKey, Str, Value};
use rsa::BoxedUint;

use super::cbor::{self, Stream};
use crate::jwt::{self, key::RsaPublicKey};

/// A signature algorithm passkeys may use, offered to the browser in
/// `pubKeyCredParams`.
///
/// PHP: `Passkeys\Algorithm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    /// ML-DSA-87 (-50).
    MlDsa87,
    /// ML-DSA-65 (-49).
    MlDsa65,
    /// ML-DSA-44 (-48).
    MlDsa44,
    /// ECDSA P-256 with SHA-256 (-7).
    Es256,
    /// RSASSA-PKCS1-v1_5 with SHA-256 (-257).
    Rs256,
}

impl Algorithm {
    /// Every algorithm, in the order registrations prefer them.
    ///
    /// PHP: `Algorithm::cases()`, on a platform that supports them all.
    pub const ALL: [Algorithm; 5] =
        [Algorithm::MlDsa87, Algorithm::MlDsa65, Algorithm::MlDsa44, Algorithm::Es256, Algorithm::Rs256];

    /// The COSE algorithm identifier (`-7`, `-257`, ...).
    pub fn id(self) -> i64 {
        match self {
            Algorithm::MlDsa87 => -50,
            Algorithm::MlDsa65 => -49,
            Algorithm::MlDsa44 => -48,
            Algorithm::Es256 => -7,
            Algorithm::Rs256 => -257,
        }
    }

    /// The algorithm a COSE identifier names.
    ///
    /// PHP: `Algorithm::tryFrom($id)`.
    pub fn from_id(id: i64) -> Option<Self> {
        Self::ALL.into_iter().find(|algorithm| algorithm.id() == id)
    }

    /// The size of an ML-DSA public key, `None` for the other algorithms.
    fn ml_dsa_key_length(self) -> Option<usize> {
        match self {
            Algorithm::MlDsa87 => Some(2592),
            Algorithm::MlDsa65 => Some(1952),
            Algorithm::MlDsa44 => Some(1312),
            Algorithm::Es256 | Algorithm::Rs256 => None,
        }
    }
}

const TYPE: i64 = 1;
const ALG: i64 = 3;
const CURVE: i64 = -1;
const X: i64 = -2;
const Y: i64 = -3;
const D: i64 = -4;
const N: i64 = -1;
const E: i64 = -2;
const PUB: i64 = -1;
const PRIV: i64 = -2;
const AKP: i64 = 7;
const ML_DSA_SEED_LENGTH: usize = 32;

/// A passkey's public key: its normalized COSE_Key map.
///
/// PHP: `Cose\Key\Key`.
#[derive(Debug, Clone, PartialEq)]
pub struct PublicKey {
    data: Array,
}

/// `/^-?\d+$/`.
fn integer_string(s: &[u8]) -> Option<i64> {
    let digits = s.strip_prefix(b"-").unwrap_or(s);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(s).ok()?.parse().ok()
}

/// `Key::normalizeIntegerEntries()`: numeric strings at `keys` become integers.
fn normalize_integers(data: &Array, keys: &[i64]) -> Array {
    data.iter()
        .map(|(k, v)| {
            let v = match (k, v) {
                (KeyRef::Int(i), Value::Str(s)) if keys.contains(&i) => integer_string(s).map_or(v.clone(), Value::Int),
                _ => v.clone(),
            };
            (k.to_owned(), v)
        })
        .collect()
}

/// `FILTER_VALIDATE_INT`.
fn filter_int(s: &[u8]) -> Option<i64> {
    match php_std::filter::filter_var(
        &php_std::filter::Value::Str(s.to_vec()),
        php_std::filter::FILTER_VALIDATE_INT,
        &php_std::filter::Options::Flags(0),
    ) {
        Ok(f) => match f.value {
            php_std::filter::Value::Int(i) => Some(i),
            _ => None,
        },
        Err(_) => None,
    }
}

/// An ML-DSA key's public key, and its seed when the key carries one.
type Akp<'a> = (&'a [u8], Option<&'a [u8]>);

impl PublicKey {
    /// Decodes a stored CBOR COSE_Key.
    ///
    /// Fails with the error message when the bytes are not exactly one CBOR
    /// map, or the map has no key type (`kty`).
    ///
    /// PHP: webauthn-lib's `getCoseKey()`, which builds a `Cose\Key\Key`.
    pub fn from_cbor(data: &[u8]) -> Result<Self, Vec<u8>> {
        let mut stream = Stream::new(data);
        let item = cbor::decode(&mut stream)?;
        if !stream.is_eof() {
            return Err("Invalid key. Presence of extra bytes.".into());
        }
        if !item.is_normalizable() {
            return Err("Invalid attestation object. Unexpected object.".into());
        }
        let Value::Array(data) = item.normalize()? else {
            return Err("Invalid attestation object. Unexpected object.".into());
        };
        if data.get(&ArrayKey::Int(TYPE)).is_none() {
            return Err("Invalid key: the type is not defined".into());
        }
        Ok(Self { data: normalize_integers(&data, &[TYPE]) })
    }

    fn get(&self, key: i64) -> Option<&Value> {
        self.data.get(&ArrayKey::Int(key))
    }

    /// The key's COSE algorithm identifier, such as `-7` for ES256.
    ///
    /// Fails with the error message when it is missing or not an integer.
    ///
    /// PHP: `Key::alg()`.
    pub fn alg(&self) -> Result<i64, Vec<u8>> {
        match self.get(ALG) {
            None => Err(format!("The key has no data at index {ALG}").into()),
            Some(Value::Int(i)) => Ok(*i),
            Some(Value::Str(s)) if filter_int(s).is_some() => Ok(filter_int(s).unwrap_or_default()),
            Some(_) => Err("Invalid key: the \"alg\" parameter must be an integer algorithm identifier".into()),
        }
    }

    /// Whether `signature` is valid for `data` under this key.
    ///
    /// An algorithm other than [`Algorithm::ALL`] fails with the error message.
    ///
    /// PHP: the algorithm's `verify()`, after `Manager::get()`.
    pub fn verify(&self, data: &[u8], signature: &[u8]) -> Result<bool, Vec<u8>> {
        match Algorithm::from_id(self.alg()?) {
            Some(Algorithm::Es256) => self.verify_es256(data, signature),
            Some(Algorithm::Rs256) => self.verify_rs256(data, signature),
            Some(algorithm) => self.verify_ml_dsa(algorithm, data, signature),
            None => Err("Unsupported algorithm".into()),
        }
    }

    /// The algorithm a passkey with this key signs with, to store with it.
    ///
    /// Fails with the error message when the key does not belong to the
    /// algorithm it names: an ML-DSA key must be a complete AKP key, and an
    /// AKP key must name an ML-DSA algorithm.
    ///
    /// PHP: `Ceremony::getAlgorithm($publicKey)`.
    pub fn algorithm(&self) -> Result<Algorithm, Vec<u8>> {
        let id = self.alg()?;
        let algorithm =
            Algorithm::from_id(id).ok_or_else(|| format!("{id} is not a valid backing value for enum Algorithm"))?;
        if let Some(length) = algorithm.ml_dsa_key_length() {
            self.akp(length).map_err(|_| "Invalid ML-DSA public key.")?;
        } else if self.is_akp() {
            return Err("Invalid algorithm for an AKP public key.".into());
        }
        Ok(algorithm)
    }

    fn is_akp(&self) -> bool {
        match self.get(TYPE) {
            Some(Value::Int(kind)) => *kind == AKP,
            Some(Value::Str(kind)) => kind.as_bytes() == b"AKP",
            _ => false,
        }
    }

    /// `AkpKey::create()` for an ML-DSA key: its public key of `length` bytes, and its seed when
    /// the key carries one.
    fn akp(&self, length: usize) -> Result<Akp<'_>, Vec<u8>> {
        if !self.is_akp() {
            return Err("Invalid AKP key. The key type does not correspond to an AKP key".into());
        }
        let public = match self.get(PUB) {
            None => return Err("Invalid AKP key. The \"pub\" parameter is missing".into()),
            Some(Value::Str(public)) if !public.is_empty() => public.as_bytes(),
            Some(_) => return Err("Invalid AKP key. The \"pub\" parameter must be a non-empty byte string".into()),
        };
        let seed = match self.get(PRIV) {
            None => None,
            Some(Value::Str(seed)) if !seed.is_empty() => Some(seed.as_bytes()),
            Some(_) => return Err("Invalid AKP key. The \"priv\" parameter must be a non-empty byte string".into()),
        };
        if public.len() != length {
            return Err(format!(
                "Invalid AKP key. The \"pub\" parameter of an ML-DSA key with the algorithm {} must be {length} bytes long",
                self.alg()?
            )
            .into());
        }
        if seed.is_some_and(|seed| seed.len() != ML_DSA_SEED_LENGTH) {
            return Err(format!(
                "Invalid AKP key. The \"priv\" parameter of an ML-DSA key must be the {ML_DSA_SEED_LENGTH}-byte seed"
            )
            .into());
        }
        Ok((public, seed))
    }

    /// `MLDSA::verify()`: a key or signature the algorithm cannot read is an invalid signature.
    fn verify_ml_dsa(&self, algorithm: Algorithm, data: &[u8], signature: &[u8]) -> Result<bool, Vec<u8>> {
        let (verification, signing) = match algorithm {
            Algorithm::MlDsa87 => (&ML_DSA_87, &ML_DSA_87_SIGNING),
            Algorithm::MlDsa65 => (&ML_DSA_65, &ML_DSA_65_SIGNING),
            Algorithm::MlDsa44 => (&ML_DSA_44, &ML_DSA_44_SIGNING),
            Algorithm::Es256 | Algorithm::Rs256 => return Err("This key cannot be used with this algorithm".into()),
        };
        let (public, seed) = self.akp(algorithm.ml_dsa_key_length().unwrap_or_default())?;
        if let Some(seed) = seed {
            let pair = PqdsaKeyPair::from_seed(signing, seed).map_err(|_| "Invalid AKP key")?;
            if pair.public_key().as_ref() != public {
                return Err(
                    "Invalid AKP key. The \"pub\" parameter is not the public key the \"priv\" seed expands to".into(),
                );
            }
        }
        Ok(verification.verify_sig(public, data, signature).is_ok())
    }

    /// `Ec2Key::create()` then ES256's checks.
    fn verify_es256(&self, data: &[u8], signature: &[u8]) -> Result<bool, Vec<u8>> {
        // CoseSignatureFixer: DER signatures become R || S.
        let signature = if signature.len() == 64 { signature.to_vec() } else { from_asn1(signature, 32)? };
        let key = normalize_integers(&self.data, &[CURVE, TYPE]);
        let at = |k: i64| key.get(&ArrayKey::Int(k));
        if !matches!(at(TYPE), Some(Value::Int(2))) && at(TYPE) != Some(&Value::Str(Str::copy_from(b"EC"))) {
            return Err("Invalid EC2 key. The key type does not correspond to an EC2 key".into());
        }
        let set = |k: i64| at(k).is_some_and(|v| *v != Value::Null);
        if !set(CURVE) || !set(X) || !set(Y) {
            return Err("Invalid EC2 key. The curve or the \"x/y\" coordinates are missing".into());
        }
        let curve = match at(CURVE) {
            Some(Value::Int(c)) if [1, 8, 2, 3, 256, 257, 258, 259].contains(c) => *c,
            Some(Value::Str(name)) => match name.as_bytes() {
                b"P-256" => 1,
                b"secp256k1" | b"P-256K" => 8,
                b"P-384" => 2,
                b"P-521" => 3,
                b"brainpoolP256r1" => 256,
                b"brainpoolP320r1" => 257,
                b"brainpoolP384r1" => 258,
                b"brainpoolP512r1" => 259,
                _ => return Err("The curve is not supported".into()),
            },
            _ => return Err("The curve is not supported".into()),
        };
        let length = match curve {
            1 | 8 | 256 => 32,
            2 | 258 => 48,
            3 => 66,
            257 => 40,
            _ => 64,
        };
        let mut coordinates = Vec::new();
        for (index, name) in [(X, "x"), (Y, "y")] {
            let Some(Value::Str(c)) = at(index) else {
                return Err(format!("Invalid type for {name} coordinate").into());
            };
            if c.len() != length {
                return Err(format!("Invalid length for {name} coordinate").into());
            }
            coordinates.push(c.clone());
        }
        if let Some(d) = at(D)
            && !matches!(d, Value::Str(s) if s.len() == length)
        {
            return Err("Invalid length for d".into());
        }
        if curve != 1 {
            return Err("This key cannot be used with this algorithm".into());
        }
        let (Ok(x), Ok(y)) =
            (p256::FieldBytes::try_from(&coordinates[0][..]), p256::FieldBytes::try_from(&coordinates[1][..]))
        else {
            return Ok(false);
        };
        let point = p256::Sec1Point::from_affine_coordinates(&x, &y, false);
        let Ok(key) = p256::ecdsa::VerifyingKey::from_sec1_point(&point) else {
            return Ok(false);
        };
        let Ok(signature) = p256::ecdsa::Signature::from_slice(&signature) else {
            return Ok(false);
        };
        use p256::ecdsa::signature::Verifier as _;
        Ok(key.verify(data, &signature).is_ok())
    }

    /// `RsaKey::create()` then RS256's checks (an unusable key is an invalid signature).
    fn verify_rs256(&self, data: &[u8], signature: &[u8]) -> Result<bool, Vec<u8>> {
        let key = normalize_integers(&self.data, &[TYPE]);
        let at = |k: i64| key.get(&ArrayKey::Int(k));
        if !matches!(at(TYPE), Some(Value::Int(3))) && at(TYPE) != Some(&Value::Str(Str::copy_from(b"RSA"))) {
            return Err("Invalid RSA key. The key type does not correspond to a RSA key".into());
        }
        let set = |k: i64| at(k).is_some_and(|v| *v != Value::Null);
        if !set(N) || !set(E) {
            return Err("Invalid RSA key. The modulus or the exponent is missing".into());
        }
        let (Some(Value::Str(n)), Some(Value::Str(e))) = (at(N), at(E)) else {
            return Err("Invalid RSA key. The modulus and the exponent shall be non-empty byte strings".into());
        };
        if n.is_empty() || e.is_empty() {
            return Err("Invalid RSA key. The modulus and the exponent shall be non-empty byte strings".into());
        }
        if n.iter().all(|b| *b == 0) {
            return Err("Invalid RSA key. The modulus shall not be zero".into());
        }
        let key = RsaPublicKey::new(BoxedUint::from_be_slice_vartime(n), BoxedUint::from_be_slice_vartime(e));
        Ok(key.is_ok_and(|key| jwt::key::verify(key, data, signature)))
    }
}

/// A forward-only reader over the DER signature (`readAsn1Content()`).
struct Der<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Der<'a> {
    fn read(&mut self, n: usize) -> &'a [u8] {
        let start = self.at.min(self.data.len());
        let end = (self.at + n).min(self.data.len());
        self.at += n;
        &self.data[start..end]
    }

    fn remaining(&self) -> isize {
        self.data.len() as isize - self.at as isize
    }

    /// `readAsn1Length()`.
    fn length(&mut self) -> Result<usize, Vec<u8>> {
        let Some(&first) = self.read(1).first() else {
            return Err("Invalid data. Truncated length.".into());
        };
        if first < 0x80 {
            return Ok(usize::from(first));
        }
        if first == 0x81 {
            let Some(&second) = self.read(1).first() else {
                return Err("Invalid data. Truncated length.".into());
            };
            if second < 0x80 {
                return Err("Invalid data. Non-minimal length encoding.".into());
            }
            return Ok(usize::from(second));
        }
        Err("Invalid data. Unsupported length encoding.".into())
    }

    /// `readAsn1Integer()`, padded to `length` bytes.
    fn integer(&mut self, length: usize) -> Result<Vec<u8>, Vec<u8>> {
        if self.read(1) != [0x02] {
            return Err("Invalid data. Should contain an integer.".into());
        }
        let n = self.length()?;
        if n == 0 {
            return Err("Invalid data. Empty integer.".into());
        }
        let mut content = self.read(n).to_vec();
        if content.len() != n {
            return Err("Invalid data. Truncated integer.".into());
        }
        if content[0] >= 0x80 {
            return Err("Invalid data. Negative integer.".into());
        }
        if content[0] == 0 {
            if n == 1 {
                return Err("Invalid signature. R and S must be positive integers.".into());
            }
            if content[1] < 0x80 {
                return Err("Invalid data. Non-minimal integer.".into());
            }
            content.remove(0);
        }
        if content.len() > length {
            return Err("Invalid data. The integer is too large for the curve.".into());
        }
        let mut padded = vec![0u8; length - content.len()];
        padded.extend_from_slice(&content);
        Ok(padded)
    }
}

/// `ECSignature::fromAsn1($signature, $length)` for a curve of `length` bytes.
fn from_asn1(signature: &[u8], length: usize) -> Result<Vec<u8>, Vec<u8>> {
    let mut der = Der { data: signature, at: 0 };
    if der.read(1) != [0x30] {
        return Err("Invalid data. Should start with a sequence.".into());
    }
    let sequence = der.length()?;
    if sequence as isize != der.remaining() {
        return Err("Invalid data. Sequence length mismatch.".into());
    }
    let mut out = der.integer(length)?;
    out.extend_from_slice(&der.integer(length)?);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use php_std::{Array, ArrayKey, Str, Value};
    use rsa::pkcs8::DecodePrivateKey as _;

    use super::{ALG, E, N, PublicKey, TYPE};
    use crate::jwt::key::{Rsa, generate_key_pair};

    #[test]
    fn verify_rs256_accepts_valid_and_rejects_tampered() {
        let pair = generate_key_pair(1024).unwrap();
        let priv_key = rsa::PrivateKey::from_pkcs8_pem(&pair.private_key).unwrap();
        let pub_key = priv_key.to_public_key();
        let sig = priv_key.pkcs1v15_sign::<rsa::sha2::Sha256>(b"webauthn-payload").unwrap();

        let mut data = Array::new();
        data.set(ArrayKey::Int(TYPE), Value::Int(3));
        data.set(ArrayKey::Int(ALG), Value::Int(-257));
        data.set(ArrayKey::Int(N), Value::Str(Str::from(Rsa::modulus(&pub_key))));
        data.set(ArrayKey::Int(E), Value::Str(Str::from(Rsa::exponent(&pub_key))));

        let cose_key = PublicKey { data };
        assert_eq!(cose_key.verify(b"webauthn-payload", &sig), Ok(true));
        assert_eq!(cose_key.verify(b"tampered-payload", &sig), Ok(false));
    }
}
