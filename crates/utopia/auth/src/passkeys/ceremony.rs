//! Passkey registration and sign-in ceremonies: the options sent to the
//! browser, the state kept in between, and the verification of what comes
//! back.
//!
//! PHP: `Utopia\Auth\Passkeys\Ceremony`, with web-auth/webauthn-lib's
//! verification steps, messages and formats: the ceremony state is its JSON
//! options, a stored record its `CredentialRecord` JSON.

use php_std::json::{self, Flags};
use php_std::url::parse_url;
use php_std::{Array, ArrayKey, Str, Value};
use sha2::{Digest, Sha256};

use super::RelyingParty;
use super::cbor::{self, Item};
use super::cose::{Algorithm, PublicKey};
use super::origin::LOCALHOST;
use crate::Error;
use crate::hash::{hash_equals, random_bytes};

/// Seconds a ceremony stays valid.
///
/// PHP: `Ceremony::TIMEOUT`.
pub const TIMEOUT: i64 = 300;

const FLAG_UP: u8 = 0x01;
const FLAG_UV: u8 = 0x04;
const FLAG_BE: u8 = 0x08;
const FLAG_BS: u8 = 0x10;
const FLAG_AT: u8 = 0x40;
const FLAG_ED: u8 = 0x80;

/// A started ceremony: options for the browser and the opaque state to keep
/// until the credential comes back.
///
/// PHP: `Passkeys\Challenge`.
#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    /// The options to send to the browser, for
    /// `PublicKeyCredential.parseCreationOptionsFromJSON()` or
    /// `parseRequestOptionsFromJSON()`.
    pub options: Array,
    /// The state to keep until the ceremony is verified.
    ///
    /// PHP: `getState()`.
    pub state: String,
}

/// A verified passkey: the record to store and the identifier to find it by.
///
/// PHP: `Passkeys\Credential`.
#[derive(Debug, Clone, PartialEq)]
pub struct Credential {
    /// The credential ID, base64url.
    pub identifier: String,
    /// The credential record to store.
    pub record: Array,
}

/// The signature counter policy: the counter must increase, except for
/// synced (backup-eligible) passkeys and authenticators without a counter
/// (always 0).
///
/// PHP: `Passkeys\Counter`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counter;

/// The strict signature counter policy: the counter must always increase.
///
/// PHP: the policy webauthn-lib applies without [`Counter`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StrictCounter;

impl Counter {
    /// Checks the `current` counter of a sign-in against the `stored` one.
    ///
    /// Passes when both are 0, the counter increased, or the passkey is
    /// backup-eligible; fails with [`Error::Counter`] otherwise.
    ///
    /// PHP: `check($credentialRecord, $currentCounter)`.
    pub fn check(&self, stored: i64, backup_eligible: Option<bool>, current: i64) -> Result<(), Error> {
        if current == 0 && stored == 0 {
            return Ok(());
        }
        if current > stored || backup_eligible == Some(true) {
            return Ok(());
        }
        Err(Error::Counter("Invalid counter.".into()))
    }
}

impl StrictCounter {
    /// Checks the `current` counter of a sign-in against the `stored` one.
    ///
    /// Fails with [`Error::Counter`] unless it increased.
    ///
    /// PHP: `check($stored, $current)`.
    pub fn check(&self, stored: i64, current: i64) -> Result<(), Error> {
        if current > stored { Ok(()) } else { Err(Error::Counter("Invalid counter.".into())) }
    }
}

fn passkey(message: impl Into<Vec<u8>>) -> Error {
    Error::Passkey(message.into())
}

// ---------------------------------------------------------------------------
// Base64 as paragonie/constant_time_encoding and webauthn-lib's Util\Base64 do it
// ---------------------------------------------------------------------------

fn b64_value(c: u8, url: bool) -> Option<u32> {
    Some(match c {
        b'A'..=b'Z' => u32::from(c - b'A'),
        b'a'..=b'z' => u32::from(c - b'a') + 26,
        b'0'..=b'9' => u32::from(c - b'0') + 52,
        b'-' if url => 62,
        b'_' if url => 63,
        b'+' if !url => 62,
        b'/' if !url => 63,
        _ => return None,
    })
}

const ALPHABET_ERROR: &str = "Base64::decode() only expects characters in the correct base64 alphabet";

/// `Base64*::decode($s, $strictPadding)`.
fn b64_decode(s: &[u8], url: bool, strict: bool) -> Result<Vec<u8>, Vec<u8>> {
    let mut len = s.len();
    if len == 0 {
        return Ok(vec![]);
    }
    if strict {
        if len.is_multiple_of(4) && s[len - 1] == b'=' {
            len -= 1;
            if s[len - 1] == b'=' {
                len -= 1;
            }
        }
        if len % 4 == 1 {
            return Err("Incorrect padding".into());
        }
        if len > 0 && s[len - 1] == b'=' {
            return Err("Incorrect padding".into());
        }
    } else {
        while len > 0 && s[len - 1] == b'=' {
            len -= 1;
        }
    }
    let s = &s[..len];
    let mut out = Vec::with_capacity(len * 3 / 4);
    let mut bad = false;
    let v = |c: u8, bad: &mut bool| {
        b64_value(c, url).unwrap_or_else(|| {
            *bad = true;
            0
        })
    };
    let (chunks, remainder) = s.as_chunks::<4>();
    for c in chunks {
        let (a, b, cc, d) = (v(c[0], &mut bad), v(c[1], &mut bad), v(c[2], &mut bad), v(c[3], &mut bad));
        out.push(((a << 2) | (b >> 4)) as u8);
        out.push(((b << 4) | (cc >> 2)) as u8);
        out.push(((cc << 6) | d) as u8);
    }
    match remainder {
        [] => {}
        [a, b, c] => {
            let (a, b, c) = (v(*a, &mut bad), v(*b, &mut bad), v(*c, &mut bad));
            out.push(((a << 2) | (b >> 4)) as u8);
            out.push(((b << 4) | (c >> 2)) as u8);
            if strict && (c << 6) & 0xff != 0 {
                bad = true;
            }
        }
        [a, b] => {
            let (a, b) = (v(*a, &mut bad), v(*b, &mut bad));
            out.push(((a << 2) | (b >> 4)) as u8);
            if strict && (b << 4) & 0xff != 0 {
                bad = true;
            }
        }
        [a] => {
            v(*a, &mut bad);
            if strict {
                bad = true;
            }
        }
        _ => unreachable!(),
    }
    if bad {
        return Err(ALPHABET_ERROR.into());
    }
    Ok(out)
}

/// `Base64UrlSafe::decodeNoPadding()`: strict, with libsodium doing the decoding.
fn decode_no_padding(s: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
    let len = s.len();
    if len == 0 {
        return Ok(vec![]);
    }
    if len.is_multiple_of(4) && (s[len - 1] == b'=' || s[len - 2] == b'=') {
        return Err("decodeNoPadding() doesn't tolerate padding".into());
    }
    if len % 4 == 1 || s[len - 1] == b'=' {
        return Err("Incorrect padding".into());
    }
    b64_decode(s, true, true)
        .map_err(|_| "sodium_base642bin(): Argument #1 ($string) must be a valid base64 string".into())
}

/// PHP's name for a value's type in a `TypeError` (`true`/`false` for booleans).
fn given(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "null".into(),
        Some(Value::Bool(true)) => "true".into(),
        Some(Value::Bool(false)) => "false".into(),
        Some(Value::Int(_)) => "int".into(),
        Some(Value::Float(_)) => "float".into(),
        Some(Value::Str(_)) => "string".into(),
        Some(Value::Array(_)) => "array".into(),
        Some(object) => super::tags::class_of(object).unwrap_or_default(),
    }
}

const DENORMALIZERS: &str = "/usr/src/code/vendor/web-auth/webauthn-lib/src/Denormalizer";

/// The members a response denormalizer requires, in its order: `Missing <key>`
/// when absent, and a string otherwise.
fn require_strings(a: &Array, keys: &[&str]) -> Result<(), Vec<u8>> {
    for key in keys {
        match get(a, key) {
            None => return Err(format!("Missing {key}").into()),
            Some(Value::Str(_)) => {}
            Some(_) => return Err(format!("Invalid parameter \"{key}\". Shall be a string.").into()),
        }
    }
    Ok(())
}

/// `AuthenticatorAssertionResponseDenormalizer::decodeBase64Url()`: strict
/// base64url (`Base64UrlSafe::decode($s, true)`), a correct padding tolerated.
fn decode_url(s: &[u8], member: &str) -> Result<Vec<u8>, Vec<u8>> {
    b64_decode(s, true, true).map_err(|_| format!("Invalid parameter \"{member}\". Shall be base64url encoded.").into())
}

/// webauthn-lib's `Util\Base64::decode()`: base64url, else standard base64.
fn decode_any(s: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
    b64_decode(s, true, false).or_else(|_| b64_decode(s, false, false)).map_err(|_| "Invalid data submitted".into())
}

/// `Base64UrlSafe::encodeUnpadded()`.
fn encode(b: &[u8]) -> String {
    crate::jwt::base64url_encode(b)
}

// ---------------------------------------------------------------------------
// PHP array helpers
// ---------------------------------------------------------------------------

fn k(name: &str) -> ArrayKey {
    ArrayKey::from_bytes(name.as_bytes())
}

fn s(v: &str) -> Value {
    Value::Str(Str::copy_from(v.as_bytes()))
}

fn get<'a>(a: &'a Array, name: &str) -> Option<&'a Value> {
    a.get(&k(name))
}

fn get_set<'a>(a: &'a Array, name: &str) -> Option<&'a Value> {
    get(a, name).filter(|v| **v != Value::Null)
}

fn string<'a>(a: &'a Array, name: &str) -> Option<&'a [u8]> {
    match get(a, name) {
        Some(Value::Str(s)) => Some(s),
        _ => None,
    }
}

fn object(pairs: Vec<(&str, Value)>) -> Array {
    pairs.into_iter().map(|(name, v)| (k(name), v)).collect()
}

fn encode_json(value: &Array) -> Result<String, Error> {
    json::encode(&Value::Array(value.clone()), Flags::THROW_ON_ERROR, json::DEFAULT_DEPTH).map_err(Error::json)
}

fn decode_json(data: &[u8]) -> Result<Value, Vec<u8>> {
    json::decode(data, Some(true), json::DEFAULT_DEPTH, Flags::THROW_ON_ERROR)
        .map_err(|e| e.message().as_bytes().to_vec())
}

// ---------------------------------------------------------------------------
// Options (the ceremony state)
// ---------------------------------------------------------------------------

/// A credential descriptor of `excludeCredentials` / `allowCredentials`.
#[derive(Debug, Clone)]
struct Descriptor {
    id: Vec<u8>,
}

/// `PublicKeyCredentialCreationOptions` / `PublicKeyCredentialRequestOptions`, as far as the checks read them.
#[derive(Debug, Clone)]
struct Options {
    challenge: Vec<u8>,
    /// `rpId` (request) or `rp.id` (creation).
    rp_id: Option<Vec<u8>>,
    user_verification: Option<Vec<u8>>,
    algorithms: Vec<i64>,
    allow: Vec<Descriptor>,
    user_id: Vec<u8>,
    /// `PublicKeyCredentialCreationOptions` (a registration).
    creation: bool,
}

fn descriptors(data: &Array, name: &str) -> Result<Vec<Descriptor>, Vec<u8>> {
    let Some(list) = get_set(data, name) else {
        return Ok(vec![]);
    };
    let Value::Array(list) = list else {
        return Err("invalid descriptors".into());
    };
    let mut out = Vec::new();
    for (_, item) in list.iter() {
        let Value::Array(item) = item else {
            return Err("invalid descriptor".into());
        };
        let id = string(item, "id").ok_or("invalid descriptor id")?;
        out.push(Descriptor { id: decode_no_padding(id)? });
    }
    Ok(out)
}

/// `$serializer->deserialize($state, ...Options::class, 'json')`.
fn decode_state(state: &[u8], creation: bool) -> Result<Options, Error> {
    let invalid = || passkey("Invalid ceremony state.");
    let parse = || -> Result<Options, Vec<u8>> {
        let Value::Array(data) = decode_json(state)? else {
            return Err("not an object".into());
        };
        let challenge = match get(&data, "challenge") {
            None => vec![],
            Some(Value::Str(c)) => decode_no_padding(c)?,
            Some(_) => return Err("challenge".into()),
        };
        let allow = descriptors(&data, if creation { "excludeCredentials" } else { "allowCredentials" })?;
        if creation {
            let rp_id = match get_set(&data, "rp") {
                None => None,
                Some(Value::Array(rp)) => match get_set(rp, "id") {
                    None => None,
                    Some(Value::Str(id)) => Some(id.to_vec()),
                    Some(_) => return Err("rp.id".into()),
                },
                Some(_) => return Err("rp".into()),
            };
            let user = match get_set(&data, "user") {
                Some(Value::Array(u)) => u.clone(),
                _ => Array::new(),
            };
            let (Some(user_id), Some(_), Some(_)) =
                (string(&user, "id"), string(&user, "name"), string(&user, "displayName"))
            else {
                return Err("user".into());
            };
            let user_id = decode_any(user_id)?;
            let mut algorithms = Vec::new();
            if let Some(params) = get_set(&data, "pubKeyCredParams") {
                let Value::Array(params) = params else {
                    return Err("pubKeyCredParams".into());
                };
                for (_, p) in params.iter() {
                    match p {
                        Value::Array(p) => match get(p, "alg") {
                            Some(Value::Int(alg)) => algorithms.push(*alg),
                            _ => return Err("alg".into()),
                        },
                        _ => return Err("param".into()),
                    }
                }
            }
            let user_verification = match get_set(&data, "authenticatorSelection") {
                Some(Value::Array(sel)) => string(sel, "userVerification").map(<[u8]>::to_vec),
                Some(_) => return Err("authenticatorSelection".into()),
                None => None,
            };
            Ok(Options { challenge, rp_id, user_verification, algorithms, allow, user_id, creation })
        } else {
            let rp_id = match get_set(&data, "rpId") {
                None => None,
                Some(Value::Str(id)) => Some(id.to_vec()),
                Some(_) => return Err("rpId".into()),
            };
            let user_verification = match get_set(&data, "userVerification") {
                None => None,
                Some(Value::Str(uv)) => Some(uv.to_vec()),
                Some(_) => return Err("userVerification".into()),
            };
            Ok(Options { challenge, rp_id, user_verification, algorithms: vec![], allow, user_id: vec![], creation })
        }
    };
    parse().map_err(|_| invalid())
}

// ---------------------------------------------------------------------------
// Credential records
// ---------------------------------------------------------------------------

/// webauthn-lib's `CredentialRecord`.
#[derive(Debug, Clone)]
struct Record {
    id: Vec<u8>,
    kind: Vec<u8>,
    transports: Value,
    attestation_type: Vec<u8>,
    trust_path: Value,
    aaguid: [u8; 16],
    public_key: Vec<u8>,
    user_handle: Vec<u8>,
    counter: i64,
    other_ui: Option<Value>,
    backup_eligible: Option<bool>,
    backup_status: Option<bool>,
    uv_initialized: Option<bool>,
}

fn uuid_parse(s: &[u8]) -> Option<[u8; 16]> {
    if s.len() != 36 {
        return None;
    }
    let mut out = [0u8; 16];
    let mut n = 0;
    let mut i = 0;
    while i < 36 {
        if [8, 13, 18, 23].contains(&i) {
            if s[i] != b'-' {
                return None;
            }
            i += 1;
            continue;
        }
        let hi = (s[i] as char).to_digit(16)?;
        let lo = (s[i + 1] as char).to_digit(16)?;
        out[n] = (hi * 16 + lo) as u8;
        n += 1;
        i += 2;
    }
    Some(out)
}

fn uuid_string(b: &[u8; 16]) -> String {
    let h = hex::encode(b);
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn optional_bool(a: &Array, name: &str) -> Result<Option<bool>, Vec<u8>> {
    match get_set(a, name) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(name.into()),
    }
}

impl Credential {
    /// The COSE algorithm of the credential's stored public key.
    pub fn algorithm(&self) -> Result<i64, Error> {
        let record = Record::decode(&self.record)?;
        PublicKey::from_cbor(&record.public_key).and_then(|key| key.algorithm()).map(Algorithm::id).map_err(passkey)
    }
}

impl Record {
    /// `decodeRecord()`.
    fn decode(record: &Array) -> Result<Record, Error> {
        let parse = || -> Result<Record, Vec<u8>> {
            let mut decoded = Vec::new();
            for key in ["publicKeyCredentialId", "credentialPublicKey", "userHandle"] {
                match get(record, key) {
                    Some(Value::Str(v)) => decoded.push(decode_any(v)?),
                    _ => return Err(format!("Missing {key}").into()),
                }
            }
            let kind = string(record, "type").ok_or("type")?.to_vec();
            let transports = match get(record, "transports") {
                Some(t @ Value::Array(_)) => t.clone(),
                _ => return Err("transports".into()),
            };
            let attestation_type = string(record, "attestationType").ok_or("attestationType")?.to_vec();
            let trust_path = match get(record, "trustPath") {
                Some(Value::Array(t)) => match get(t, "x5c") {
                    Some(x5c @ Value::Array(_)) => Value::Array(object(vec![("x5c", x5c.clone())])),
                    _ if t.is_empty() => Value::Array(Array::new()),
                    _ if string(t, "type") == Some(b"Webauthn\\TrustPath\\EmptyTrustPath") => {
                        Value::Array(Array::new())
                    }
                    _ => return Err("trustPath".into()),
                },
                _ => return Err("trustPath".into()),
            };
            let aaguid = string(record, "aaguid").and_then(uuid_parse).ok_or("aaguid")?;
            let counter = match get(record, "counter") {
                Some(Value::Int(c)) => *c,
                _ => return Err("counter".into()),
            };
            let other_ui = match get_set(record, "otherUI") {
                None => None,
                Some(v @ Value::Array(_)) => Some(v.clone()),
                Some(_) => return Err("otherUI".into()),
            };
            let mut decoded = decoded.into_iter();
            Ok(Record {
                id: decoded.next().unwrap_or_default(),
                public_key: decoded.next().unwrap_or_default(),
                user_handle: decoded.next().unwrap_or_default(),
                kind,
                transports,
                attestation_type,
                trust_path,
                aaguid,
                counter,
                other_ui,
                backup_eligible: optional_bool(record, "backupEligible")?,
                backup_status: optional_bool(record, "backupStatus")?,
                uv_initialized: optional_bool(record, "uvInitialized")?,
            })
        };
        parse().map_err(|_| passkey("Invalid credential record."))
    }

    /// The record as webauthn-lib serializes it (null fields left out).
    fn to_array(&self) -> Array {
        let mut a = object(vec![
            ("publicKeyCredentialId", s(&encode(&self.id))),
            ("type", Value::Str(Str::from(self.kind.clone()))),
            ("transports", self.transports.clone()),
            ("attestationType", Value::Str(Str::from(self.attestation_type.clone()))),
            ("trustPath", self.trust_path.clone()),
            ("aaguid", s(&uuid_string(&self.aaguid))),
            ("credentialPublicKey", s(&encode(&self.public_key))),
            ("userHandle", s(&encode(&self.user_handle))),
            ("counter", Value::Int(self.counter)),
        ]);
        if let Some(ui) = &self.other_ui {
            a.set(k("otherUI"), ui.clone());
        }
        for (name, v) in [
            ("backupEligible", self.backup_eligible),
            ("backupStatus", self.backup_status),
            ("uvInitialized", self.uv_initialized),
        ] {
            if let Some(b) = v {
                a.set(k(name), Value::Bool(b));
            }
        }
        a
    }

    /// The descriptor of `excludeCredentials`.
    fn descriptor(&self) -> Value {
        let mut d = object(vec![("type", Value::Str(Str::from(self.kind.clone()))), ("id", s(&encode(&self.id)))]);
        if matches!(&self.transports, Value::Array(t) if !t.is_empty()) {
            d.set(k("transports"), self.transports.clone());
        }
        Value::Array(d)
    }
}

// ---------------------------------------------------------------------------
// The credential the browser returns
// ---------------------------------------------------------------------------

/// `CollectedClientData`.
#[derive(Debug, Clone)]
struct ClientData {
    raw: Vec<u8>,
    kind: Vec<u8>,
    challenge: Vec<u8>,
    origin: Vec<u8>,
    top_origin: Option<Value>,
    cross_origin: bool,
}

impl ClientData {
    fn parse(raw: Vec<u8>) -> Result<Self, Vec<u8>> {
        let data = match decode_json(&raw)? {
            Value::Array(data) => data,
            other => {
                return Err(format!(
                    "Webauthn\\CollectedClientData::create(): Argument #2 ($data) must be of type array, {} given, called in {DENORMALIZERS}/CollectedClientDataDenormalizer.php on line 27",
                    given(Some(&other))
                ).into());
            }
        };
        let kind = match get_set(&data, "type") {
            Some(Value::Str(t)) if !t.is_empty() => t.clone(),
            _ => return Err("Invalid parameter \"type\". Shall be a non-empty string.".into()),
        };
        let challenge = match get_set(&data, "challenge") {
            None => vec![],
            Some(Value::Str(c)) => decode_no_padding(c)?,
            Some(_) => return Err("Invalid parameter \"challenge\". Shall be a string.".into()),
        };
        if challenge.is_empty() {
            return Err("Invalid parameter \"challenge\". Shall not be empty.".into());
        }
        let origin = match get_set(&data, "origin") {
            Some(Value::Str(o)) if !o.is_empty() => o.clone(),
            _ => return Err("Invalid parameter \"origin\". Shall be a non-empty string.".into()),
        };
        let top_origin = match get_set(&data, "topOrigin") {
            None => None,
            Some(t @ Value::Str(_)) => Some(t.clone()),
            other => {
                return Err(format!(
                    "Cannot assign {} to property Webauthn\\CollectedClientData::$topOrigin of type ?string",
                    given(other)
                )
                .into());
            }
        };
        let cross_origin = match get_set(&data, "crossOrigin") {
            None => false,
            Some(Value::Bool(b)) => *b,
            other => {
                return Err(format!(
                    "Cannot assign {} to property Webauthn\\CollectedClientData::$crossOrigin of type bool",
                    given(other)
                )
                .into());
            }
        };
        if let Some(token_binding) = get_set(&data, "tokenBinding") {
            check_token_binding(token_binding)?;
        }
        Ok(ClientData { raw, kind: kind.to_vec(), challenge, origin: origin.to_vec(), top_origin, cross_origin })
    }
}

/// `CollectedClientData::checkTokenBinding()`: the reserved `tokenBinding`
/// member, when sent, is a `TokenBinding` dictionary; its value is not used.
fn check_token_binding(token_binding: &Value) -> Result<(), Vec<u8>> {
    let Value::Array(token_binding) = token_binding else {
        return Err("Invalid parameter \"tokenBinding\". Shall be an object.".into());
    };
    let status = string(token_binding, "status");
    if !matches!(status, Some(b"present" | b"supported" | b"not-supported")) {
        return Err(
            "Invalid parameter \"tokenBinding.status\". Shall be \"present\", \"supported\" or \"not-supported\"."
                .into(),
        );
    }
    if status == Some(b"present".as_slice()) && string(token_binding, "id").is_none_or(<[u8]>::is_empty) {
        return Err(
            "Invalid parameter \"tokenBinding.id\". Shall be a non-empty string when the status is \"present\".".into(),
        );
    }
    Ok(())
}

/// `AuthenticatorData`.
#[derive(Debug, Clone)]
struct AuthData {
    raw: Vec<u8>,
    rp_id_hash: Vec<u8>,
    flags: u8,
    sign_count: i64,
    attested: Option<(Vec<u8>, [u8; 16], Vec<u8>)>,
}

fn read<'a>(data: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8], Vec<u8>> {
    let end = (*at + n).min(data.len());
    let out = &data[*at..end];
    if out.len() != n {
        return Err(format!("Out of range. Expected: {n}, read: {}.", out.len()).into());
    }
    *at = end;
    Ok(out)
}

/// One CBOR item of `data` from `at` (cbor-php's decoder on webauthn-lib's stream).
fn cbor_item(data: &[u8], at: &mut usize) -> Result<Item, Vec<u8>> {
    let mut stream = cbor::Stream::new(&data[*at..]);
    let item = cbor::decode(&mut stream)?;
    *at += stream.position();
    Ok(item)
}

impl AuthData {
    fn parse(raw: Vec<u8>) -> Result<Self, Vec<u8>> {
        let mut at = 0;
        let rp_id_hash = read(&raw, &mut at, 32)?.to_vec();
        let flags = read(&raw, &mut at, 1)?[0];
        let count = read(&raw, &mut at, 4)?;
        let sign_count = i64::from(u32::from_be_bytes([count[0], count[1], count[2], count[3]]));
        let mut attested = None;
        if flags & FLAG_AT != 0 {
            let aaguid: [u8; 16] = read(&raw, &mut at, 16)?.try_into().unwrap_or_default();
            let len = read(&raw, &mut at, 2)?;
            let len = usize::from(u16::from_be_bytes([len[0], len[1]]));
            let id = read(&raw, &mut at, len)?.to_vec();
            let start = at;
            let key = cbor_item(&raw, &mut at)?;
            if !matches!(key, Item::Map(_)) {
                return Err("The data does not contain a valid credential public key.".into());
            }
            attested = Some((id, aaguid, raw[start..at].to_vec()));
        }
        if flags & FLAG_ED != 0 {
            // AuthenticationExtensionLoader::load(): a definite map that normalizes.
            let extensions = cbor_item(&raw, &mut at)?;
            if !matches!(extensions, Item::Map(_)) {
                return Err("Invalid extension object".into());
            }
            extensions.normalize()?;
        }
        if at != raw.len() {
            return Err("Invalid authentication data. Presence of extra bytes.".into());
        }
        Ok(AuthData { raw, rp_id_hash, flags, sign_count, attested })
    }

    fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

/// `AuthenticatorAttestationResponse` / `AuthenticatorAssertionResponse`.
#[derive(Debug, Clone)]
enum Response {
    Attestation { client: ClientData, auth: AuthData, fmt: Vec<u8>, transports: Value },
    Assertion { client: ClientData, auth: AuthData, signature: Vec<u8>, user_handle: Option<Vec<u8>> },
}

impl Response {
    fn client(&self) -> &ClientData {
        match self {
            Response::Attestation { client, .. } | Response::Assertion { client, .. } => client,
        }
    }

    fn auth(&self) -> &AuthData {
        match self {
            Response::Attestation { auth, .. } | Response::Assertion { auth, .. } => auth,
        }
    }
}

/// `AttestationObjectDenormalizer` and the `none` attestation statement:
/// the format and the authenticator data.
fn attestation_object(data: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Vec<u8>> {
    let mut stream = cbor::Stream::new(data);
    let parsed = cbor::decode(&mut stream)?;
    if !parsed.is_normalizable() {
        return Err("Invalid attestation object. Unexpected object.".into());
    }
    let normalized = parsed.normalize()?;
    if !stream.is_eof() {
        return Err("Invalid attestation object. Presence of extra bytes.".into());
    }
    let Value::Array(object) = normalized else {
        // `$attestationObject['authData'] ?? ...` on an object that is not ArrayAccess.
        if let Some(class) = super::tags::class_of(&normalized) {
            return Err(format!("Cannot use object of type {class} as array").into());
        }
        return Err("Invalid attestation object. Missing \"authData\" field.".into());
    };
    let Some(auth) = object.get(&k("authData")).filter(|v| **v != Value::Null) else {
        return Err("Invalid attestation object. Missing \"authData\" field.".into());
    };
    let fmt = match get(&object, "fmt") {
        Some(Value::Str(f)) => f.clone(),
        other => {
            return Err(format!(
                "Webauthn\\AttestationStatement\\AttestationStatementSupportManager::get(): Argument #1 ($name) must be of type string, {} given, called in {DENORMALIZERS}/AttestationStatementDenormalizer.php on line 25",
                given(other)
            ).into());
        }
    };
    if fmt != "none" {
        return Err([b"The attestation statement format \"".as_slice(), &fmt, b"\" is not supported."].concat());
    }
    if !matches!(get_set(&object, "attStmt"), None | Some(Value::Array(_))) {
        return Err("Invalid attestation object".into());
    }
    if matches!(get_set(&object, "attStmt"), Some(Value::Array(a)) if !a.is_empty()) {
        return Err("Invalid attestation object".into());
    }
    let auth = match auth {
        Value::Str(b) => b.clone(),
        Value::Int(i) => Str::from(i.to_string().into_bytes()),
        Value::Float(f) => Str::from(php_std::number::to_string(*f).into_bytes()),
        Value::Bool(true) => Str::from("1"),
        _ => Str::default(),
    };
    Ok((fmt.to_vec(), auth.to_vec()))
}

/// `decodeCredential()`: the credential's raw ID and response.
fn decode_credential(credential: &Array) -> Result<(Vec<u8>, Response), Error> {
    for key in ["id", "rawId", "type"] {
        if string(credential, key).is_none() {
            return Err(passkey(format!("Invalid credential: missing \"{key}\".")));
        }
    }
    let Some(Value::Array(response)) = get_set(credential, "response") else {
        return Err(passkey("Invalid credential: missing \"response\"."));
    };
    let parse = || -> Result<(Vec<u8>, Response), Vec<u8>> {
        if string(credential, "type") != Some(b"public-key".as_slice()) {
            return Err("Invalid parameter \"type\". Shall be \"public-key\".".into());
        }
        let id = decode_no_padding(string(credential, "id").unwrap_or_default())?;
        let raw_id = decode_any(string(credential, "rawId").unwrap_or_default())?;
        if !hash_equals(&id, &raw_id) {
            return Err("Invalid ID".into());
        }
        let response = if get(response, "attestationObject").is_some() {
            let file = "AuthenticatorAttestationResponseDenormalizer";
            require_strings(response, &["clientDataJSON", "attestationObject"])?;
            let client = decode_no_padding(string(response, "clientDataJSON").unwrap_or_default())?;
            let object = decode_any(string(response, "attestationObject").unwrap_or_default())?;
            let client = ClientData::parse(client)?;
            let (fmt, auth) = attestation_object(&object)?;
            let transports = match get_set(response, "transports") {
                None => Value::Array(Array::new()),
                Some(t @ Value::Array(_)) => t.clone(),
                Some(other) => {
                    return Err(format!(
                        "Webauthn\\AuthenticatorAttestationResponse::create(): Argument #3 ($transports) must be of type array, {} given, called in {DENORMALIZERS}/{file}.php on line 61",
                        given(Some(other))
                    ).into());
                }
            };
            Response::Attestation { client, auth: AuthData::parse(auth)?, fmt, transports }
        } else if get(response, "signature").is_some() {
            let file = "AuthenticatorAssertionResponseDenormalizer";
            require_strings(response, &["authenticatorData", "signature", "clientDataJSON"])?;
            let auth = decode_url(string(response, "authenticatorData").unwrap_or_default(), "authenticatorData")?;
            let signature = decode_url(string(response, "signature").unwrap_or_default(), "signature")?;
            let client = decode_no_padding(string(response, "clientDataJSON").unwrap_or_default())?;
            let user_handle = match get_set(response, "userHandle") {
                None => None,
                Some(Value::Str(h)) if h.is_empty() => Some(vec![]),
                Some(Value::Str(h)) => Some(decode_url(h, "userHandle")?),
                Some(other) => {
                    return Err(format!(
                        "Webauthn\\Denormalizer\\{file}::decodeBase64Url(): Argument #1 ($encoded) must be of type string, {} given, called in {DENORMALIZERS}/{file}.php on line 49",
                        given(Some(other))
                    ).into());
                }
            };
            let client = ClientData::parse(client)?;
            Response::Assertion { client, auth: AuthData::parse(auth)?, signature, user_handle }
        } else {
            return Err("Unable to create the response object".into());
        };
        Ok((raw_id, response))
    };
    parse().map_err(|m| passkey([b"Invalid credential: ".as_slice(), &m].concat()))
}

// ---------------------------------------------------------------------------
// The ceremony
// ---------------------------------------------------------------------------

/// WebAuthn registration and sign-in for one relying party: discoverable
/// credentials, required user verification, no attestation.
///
/// PHP: `Passkeys\Ceremony`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ceremony {
    /// The relying party the ceremonies run for.
    pub relying_party: RelyingParty,
}

/// `getIdentifier()`: SHA-256 (hex) of the credential ID.
fn identifier(credential_id: &[u8]) -> String {
    hex::encode(Sha256::digest(credential_id))
}

fn random32() -> Vec<u8> {
    let mut b = vec![0u8; 32];
    random_bytes(&mut b);
    b
}

/// `CheckAllowedOrigins`: origins as `scheme://host[:port]`.
fn build_origin(scheme: &[u8], host: &[u8], port: Option<u16>) -> Vec<u8> {
    let mut out = [scheme, b"://", host].concat();
    if let Some(p) = port {
        let default = match scheme {
            b"https" => Some(443),
            b"http" => Some(80),
            _ => None,
        };
        if default != Some(p) {
            out.extend_from_slice(format!(":{p}").as_bytes());
        }
    }
    out
}

fn is_subdomain_of(sub: &[u8], domain: &[u8]) -> bool {
    [b".", sub].concat().ends_with(&[b".", domain].concat())
}

/// `CheckAllowedOrigins`: `scheme://host[:port]` origins and raw facet
/// identifiers (such as `android:apk-key-hash:...`) matched verbatim.
struct Origins {
    full: Vec<Vec<u8>>,
    raw: Vec<Vec<u8>>,
}

impl Origins {
    /// `new CheckAllowedOrigins($allowedOrigins)`, which the validator builds
    /// before running any check.
    fn parse(allowed: &[Vec<u8>]) -> Result<Self, Vec<u8>> {
        let mut origins = Self { full: Vec::new(), raw: Vec::new() };
        for entry in allowed {
            let Some(p) = parse_url(entry) else {
                return Err([b"Invalid origin: ", &entry[..]].concat());
            };
            match (p.scheme(), p.host()) {
                (Some(scheme), Some(host)) => origins.full.push(build_origin(&scheme, &host, p.port())),
                (Some(_), None) => origins.raw.push(entry.clone()),
                (None, host) => {
                    let host = host.map(|h| h.into_owned()).unwrap_or_else(|| entry.clone());
                    origins.full.push(build_origin(b"https", &host, None));
                }
            }
        }
        Ok(origins)
    }

    /// `process()`. The ceremony never passes an empty list, so the library's
    /// fallback to the RP ID does not apply.
    fn check(&self, origin: &[u8]) -> Result<(), Vec<u8>> {
        if self.raw.iter().any(|r| r == origin) {
            return Ok(());
        }
        let Some(parsed) = parse_url(origin) else {
            return Err("Invalid origin. Unable to parse the origin.".into());
        };
        if let (Some(scheme), Some(host)) = (parsed.scheme(), parsed.host()) {
            if self.full.contains(&build_origin(&scheme, &host, parsed.port())) {
                return Ok(());
            }
            let subdomain = self.full.iter().any(|f| {
                let Some(a) = parse_url(f) else {
                    return false;
                };
                match (a.scheme(), a.host()) {
                    (Some(s), Some(h)) => s == scheme && a.port() == parsed.port() && is_subdomain_of(&host, &h),
                    _ => false,
                }
            });
            if subdomain {
                return Err("Invalid origin. Subdomains are not allowed.".into());
            }
        }
        Err("Invalid origin. Not in the list of allowed origins.".into())
    }
}

impl Ceremony {
    /// Ceremonies for `relying_party`.
    ///
    /// PHP: `new Ceremony($relyingParty)`.
    pub fn new(relying_party: RelyingParty) -> Self {
        Self { relying_party }
    }

    fn start(mut options: Array) -> Result<Challenge, Error> {
        let state = encode_json(&options)?;
        // The library drops empty transports, but some clients (Flutter
        // passkeys) require the key: the options carry it, the state not.
        for key in ["excludeCredentials", "allowCredentials"] {
            if let Some(Value::Array(descriptors)) = options.get_mut(&k(key)) {
                *descriptors = descriptors
                    .values()
                    .map(|descriptor| match descriptor {
                        Value::Array(d) if !d.contains_key(&k("transports")) => {
                            let mut d = d.clone();
                            d.set(k("transports"), Value::Array(Array::new()));
                            Value::Array(d)
                        }
                        other => other.clone(),
                    })
                    .collect();
            }
        }
        Ok(Challenge { options, state })
    }

    /// Starts registering a passkey for the user `name`, shown as
    /// `display_name`.
    ///
    /// The user's existing `records` are excluded, so an authenticator is
    /// not registered twice, and lend the new passkey their user handle.
    ///
    /// PHP: `register($name, $displayName, $records)`.
    pub fn register(&self, name: &[u8], display_name: &[u8], records: &[Array]) -> Result<Challenge, Error> {
        let existing = records.iter().map(Record::decode).collect::<Result<Vec<_>, _>>()?;
        let user_handle = existing.first().map(|r| r.user_handle.clone()).unwrap_or_else(random32);
        let rp = &self.relying_party;
        let params =
            |alg: Algorithm| Value::Array(object(vec![("type", s("public-key")), ("alg", Value::Int(alg.id()))]));
        Self::start(object(vec![
            ("challenge", s(&encode(&random32()))),
            ("timeout", Value::Int(TIMEOUT * 1000)),
            ("rp", Value::Array(object(vec![("id", s(&rp.id)), ("name", s(&rp.name))]))),
            (
                "user",
                Value::Array(object(vec![
                    ("id", s(&encode(&user_handle))),
                    ("name", Value::Str(Str::copy_from(name))),
                    ("displayName", Value::Str(Str::copy_from(display_name))),
                ])),
            ),
            (
                "pubKeyCredParams",
                Value::Array([params(Algorithm::Es256), params(Algorithm::Rs256)].into_iter().collect()),
            ),
            (
                "authenticatorSelection",
                Value::Array(object(vec![
                    ("requireResidentKey", Value::Bool(true)),
                    ("userVerification", s("required")),
                    ("residentKey", s("required")),
                ])),
            ),
            ("attestation", s("none")),
            ("excludeCredentials", Value::Array(existing.iter().map(Record::descriptor).collect())),
        ]))
    }

    /// Starts a usernameless sign-in.
    ///
    /// PHP: `authenticate()`.
    pub fn authenticate(&self) -> Result<Challenge, Error> {
        Self::start(object(vec![
            ("challenge", s(&encode(&random32()))),
            ("timeout", Value::Int(TIMEOUT * 1000)),
            ("rpId", s(&self.relying_party.id)),
            ("allowCredentials", Value::Array(Array::new())),
            ("userVerification", s("required")),
        ]))
    }

    /// The identifier of the passkey a sign-in credential claims to be, to
    /// look up its record before verifying.
    ///
    /// PHP: `identify($credential)`.
    pub fn identify(&self, credential: &Array) -> Result<String, Error> {
        Ok(identifier(&decode_credential(credential)?.0))
    }

    /// Verifies the credential the browser returned for a registration
    /// started with `state`, returning the passkey to store.
    ///
    /// Fails with [`Error::Passkey`] when any check fails: the challenge,
    /// origin, relying party, user presence and verification, or the format.
    ///
    /// PHP: `verifyRegistration($state, $credential)`.
    pub fn verify_registration(&self, state: &[u8], credential: &Array) -> Result<Credential, Error> {
        let options = decode_state(state, true)?;
        let (_, response) = decode_credential(credential)?;
        if !matches!(response, Response::Attestation { .. }) {
            return Err(passkey("Expected an attestation response."));
        }
        assert_same_origin(&response)?;
        let allowed = self.allowed_origins(&response.client().origin)?;
        let record = self.check_registration(&options, &response, &allowed).map_err(failed)?;
        Ok(Credential { identifier: identifier(&record.id), record: record.to_array() })
    }

    /// Verifies a sign-in started with `state` against the passkey's stored
    /// `record`, returning the record updated (counter, backup state) to
    /// store back.
    ///
    /// Fails with [`Error::Passkey`] when a check, the signature or the
    /// counter fails, or the passkey's backup eligibility changed.
    ///
    /// PHP: `verifyAuthentication($state, $credential, $record)`.
    pub fn verify_authentication(&self, state: &[u8], credential: &Array, record: &Array) -> Result<Credential, Error> {
        let options = decode_state(state, false)?;
        let (_, response) = decode_credential(credential)?;
        if !matches!(response, Response::Assertion { .. }) {
            return Err(passkey("Expected an assertion response."));
        }
        assert_same_origin(&response)?;
        let allowed = self.allowed_origins(&response.client().origin)?;
        let stored = Record::decode(record)?;
        let backup_eligible = stored.backup_eligible;
        let verified = self.check_assertion(stored, &options, &response, &allowed).map_err(failed)?;
        if backup_eligible.is_some() && verified.backup_eligible != backup_eligible {
            return Err(passkey("Backup eligibility changed."));
        }
        Ok(Credential { identifier: identifier(&verified.id), record: verified.to_array() })
    }

    /// `getAllowedOrigins()`: the exact origins to check a response against. A
    /// portless localhost origin allows any port, since development servers
    /// pick their own, and a wildcard origin such as `https://*.example.com`
    /// allows any subdomain on the default port.
    fn allowed_origins(&self, origin: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
        let parts = parse_url(origin);
        let plain = parts.as_ref().is_some_and(|p| {
            p.scheme().is_some()
                && p.host().is_some()
                && p.path().is_none()
                && p.query().is_none()
                && p.fragment().is_none()
                && p.user().is_none()
        });
        let scheme = parts.as_ref().and_then(|p| p.scheme()).unwrap_or_default();
        let host = parts.as_ref().and_then(|p| p.host()).unwrap_or_default();
        let port = parts.as_ref().and_then(|p| p.port());
        let wildcard = [&scheme[..], b"://*"].concat();
        let mut origins: Vec<Vec<u8>> = Vec::new();
        for allowed in &self.relying_party.origins {
            let allowed = allowed.as_bytes();
            if !allowed.contains(&b'*') {
                origins.push(allowed.to_vec());
            } else if plain
                && port.is_none()
                && allowed.starts_with(&[&wildcard[..], b"."].concat())
                && host.ends_with(&allowed[wildcard.len()..])
            {
                origins.push(origin.to_vec());
            }
        }
        if plain
            && port.is_some()
            && self.relying_party.id == LOCALHOST
            && *host == *LOCALHOST.as_bytes()
            && origins.contains(&[&scheme[..], b"://", LOCALHOST.as_bytes()].concat())
        {
            origins.push(origin.to_vec());
        }
        // An empty list would let the library fall back to matching the RP ID alone.
        if origins.is_empty() {
            return Err(passkey([b"Origin \"", origin, b"\" is not allowed."].concat()));
        }
        let mut unique: Vec<Vec<u8>> = Vec::with_capacity(origins.len());
        for o in origins {
            if !unique.contains(&o) {
                unique.push(o);
            }
        }
        Ok(unique)
    }

    /// `AuthenticatorAttestationResponseValidator::check()`.
    fn check_registration(
        &self,
        options: &Options,
        response: &Response,
        allowed: &[Vec<u8>],
    ) -> Result<Record, Vec<u8>> {
        let origins = Origins::parse(allowed)?;
        let Response::Attestation { auth, transports, fmt, .. } = response else {
            return Err("Expected an attestation response.".into());
        };
        let Some((id, aaguid, public_key)) = &auth.attested else {
            return Err("Not attested credential data".into());
        };
        let mut record = Record {
            id: id.clone(),
            kind: b"public-key".to_vec(),
            transports: transports.clone(),
            attestation_type: if fmt == b"none" { b"none".to_vec() } else { fmt.clone() },
            trust_path: Value::Array(Array::new()),
            aaguid: *aaguid,
            public_key: public_key.clone(),
            user_handle: options.user_id.clone(),
            counter: auth.sign_count,
            other_ui: None,
            backup_eligible: None,
            backup_status: None,
            uv_initialized: None,
        };
        self.check_client_data(options, response, &origins)?;
        self.check_rp_id_hash(options, response)?;
        check_presence_and_verification(options, auth)?;
        let key = PublicKey::from_cbor(public_key)?;
        let algorithms = if options.algorithms.is_empty() { vec![-7, -257] } else { options.algorithms.clone() };
        let alg = key.alg()?;
        if !algorithms.contains(&alg) {
            let list: Vec<String> = algorithms.iter().map(i64::to_string).collect();
            return Err(format!("Invalid algorithm. Expected one of {} but got {alg}", list.join(", ")).into());
        }
        if id.len() > 1023 {
            return Err("Credential ID too long.".into());
        }
        record.counter = auth.sign_count;
        record.backup_eligible = Some(auth.has(FLAG_BE));
        record.backup_status = Some(auth.has(FLAG_BS));
        record.uv_initialized = Some(auth.has(FLAG_UV));
        Ok(record)
    }

    /// `AuthenticatorAssertionResponseValidator::check()`.
    fn check_assertion(
        &self,
        mut record: Record,
        options: &Options,
        response: &Response,
        allowed: &[Vec<u8>],
    ) -> Result<Record, Vec<u8>> {
        let origins = Origins::parse(allowed)?;
        let Response::Assertion { auth, signature, user_handle, client } = response else {
            return Err("Expected an assertion response.".into());
        };
        if !options.allow.is_empty() && !options.allow.iter().any(|d| hash_equals(&d.id, &record.id)) {
            return Err("The credential ID is not allowed.".into());
        }
        // The stored user handle is the expected one.
        if let Some(h) = user_handle.as_ref().filter(|h| !h.is_empty())
            && !hash_equals(&record.user_handle, h)
        {
            return Err("Invalid user handle".into());
        }
        self.check_client_data(options, response, &origins)?;
        self.check_rp_id_hash(options, response)?;
        check_presence_and_verification(options, auth)?;
        let key = PublicKey::from_cbor(&record.public_key)?;
        let mut signed = auth.raw.clone();
        signed.extend_from_slice(&Sha256::digest(&client.raw));
        if !key.verify(&signed, signature)? {
            return Err("Invalid signature.".into());
        }
        // CheckBackupEligibilityIsUnchanged: the BE flag is fixed at creation.
        if record.backup_eligible.is_some_and(|eligible| eligible != auth.has(FLAG_BE)) {
            return Err("The backup eligibility flag does not match the value recorded for the credential.".into());
        }
        if auth.sign_count != 0 || record.counter != 0 {
            Counter
                .check(record.counter, record.backup_eligible, auth.sign_count)
                .map_err(|e| e.message().into_owned())?;
        }
        record.counter = auth.sign_count;
        // Recorded only when the record has none yet, as stored before the flag was tracked.
        record.backup_eligible = record.backup_eligible.or(Some(auth.has(FLAG_BE)));
        record.backup_status = Some(auth.has(FLAG_BS));
        if record.uv_initialized == Some(false) {
            record.uv_initialized = Some(auth.has(FLAG_UV));
        }
        Ok(record)
    }

    /// `CheckClientDataCollectorType`, `CheckChallenge`, `CheckAllowedOrigins`.
    fn check_client_data(&self, options: &Options, response: &Response, origins: &Origins) -> Result<(), Vec<u8>> {
        let client = response.client();
        if client.kind != b"webauthn.get" && client.kind != b"webauthn.create" {
            return Err("No client data collector found.".into());
        }
        // WebauthnAuthenticationCollector: the type of the ceremony the options were created for.
        let expected: &[u8] = if options.creation { b"webauthn.create" } else { b"webauthn.get" };
        if client.kind != expected {
            return Err([b"The client data type is not \"".as_slice(), expected, b"\"."].concat());
        }
        if options.challenge.is_empty() || !hash_equals(&options.challenge, &client.challenge) {
            return Err("Invalid challenge.".into());
        }
        origins.check(&client.origin)
    }

    /// `CheckRelyingPartyIdIdHash`.
    fn check_rp_id_hash(&self, options: &Options, response: &Response) -> Result<(), Vec<u8>> {
        let rp_id = options.rp_id.clone().unwrap_or_else(|| self.relying_party.id.as_bytes().to_vec());
        if !hash_equals(&Sha256::digest(&rp_id), &response.auth().rp_id_hash) {
            return Err("rpId hash mismatch.".into());
        }
        Ok(())
    }
}

/// `CheckUserWasPresent`, `CheckUserVerification`, `CheckBackupBitsAreConsistent`.
fn check_presence_and_verification(options: &Options, auth: &AuthData) -> Result<(), Vec<u8>> {
    if !auth.has(FLAG_UP) {
        return Err("User was not present".into());
    }
    if options.user_verification.as_deref() == Some(b"required".as_slice()) && !auth.has(FLAG_UV) {
        return Err("User authentication required.".into());
    }
    if !auth.has(FLAG_BE) && auth.has(FLAG_BS) {
        return Err("Backup up bit is set but the backup is not eligible.".into());
    }
    Ok(())
}

/// `assertSameOrigin()`: no cross-origin (iframe) ceremonies.
fn assert_same_origin(response: &Response) -> Result<(), Error> {
    let client = response.client();
    if client.cross_origin || client.top_origin.is_some() {
        return Err(passkey("Cross-origin ceremonies are not allowed."));
    }
    Ok(())
}

/// `guard()`: every verification failure reported the same way.
fn failed(message: Vec<u8>) -> Error {
    passkey([b"Credential verification failed: ".as_slice(), &message].concat())
}
