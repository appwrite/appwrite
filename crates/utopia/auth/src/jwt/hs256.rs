//! Pure-Rust HS256 JWT signing and verification with serde claims.

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Claim, Header, base64url_decode, base64url_encode, hs256};
use crate::Error;

/// Base64url-encoded `{"typ":"JWT","alg":"HS256"}`.
const HS256_HEADER: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9";

/// Signs and verifies HS256 JWTs with a shared secret.
///
/// Works with any [`Serialize`] / [`DeserializeOwned`] claims struct without
/// requiring `iss` or `aud`, and also implements `SignatureCheck` for
/// `Verifier` when the `service` feature is enabled.
///
/// ```
/// use serde::{Deserialize, Serialize};
/// use utopia_auth::jwt::Hs256;
///
/// #[derive(Debug, PartialEq, Serialize, Deserialize)]
/// struct Claims {
///     iat: u64,
///     exp: u64,
///     sub: String,
/// }
///
/// let jwt = Hs256::new(b"secret")?;
/// let token = jwt.sign(&Claims { iat: 1_000, exp: 1_060, sub: "user-1".into() })?;
/// let claims: Claims = jwt.verify(&token, 1_030, 0)?;
/// assert_eq!(claims.sub, "user-1");
/// # Ok::<(), utopia_auth::Error>(())
/// ```
///
/// PHP: `Utopia\Auth\Verifiers\Symmetric` (verification) and `Ahc\Jwt\JWT` (bare HS256 signing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hs256 {
    secret: Vec<u8>,
}

impl Hs256 {
    /// A signer and verifier with `secret`.
    ///
    /// Fails with [`Error::Exception`] when the secret is empty or `"0"`.
    ///
    /// PHP: `new Verifiers\Symmetric($secret)`.
    pub fn new(secret: &[u8]) -> Result<Self, Error> {
        if secret.is_empty() || secret == b"0" {
            return Err(Error::Exception("A signing secret is required".into()));
        }
        Ok(Self { secret: secret.to_vec() })
    }

    #[cfg(feature = "service")]
    pub(crate) fn secret(&self) -> &[u8] {
        &self.secret
    }

    /// Signs `claims` (which must serialize to a JSON object) as a compact HS256
    /// JWT with header `{"typ":"JWT","alg":"HS256"}`.
    ///
    /// Fails with [`Error::Json`] if serialization fails or
    /// [`Error::InvalidArgument`] if `claims` does not serialize to a JSON object.
    pub fn sign<T: Serialize>(&self, claims: &T) -> Result<String, Error> {
        let payload = serde_json::to_vec(claims).map_err(|e| Error::Json(e.to_string()))?;
        if payload.first() != Some(&b'{') {
            return Err(Error::InvalidArgument("Claims must serialize to a JSON object".into()));
        }
        let encoded_payload = base64url_encode(&payload);
        let mut signing_input = String::with_capacity(HS256_HEADER.len() + 1 + encoded_payload.len());
        signing_input.push_str(HS256_HEADER);
        signing_input.push('.');
        signing_input.push_str(&encoded_payload);
        let signature = hs256(&self.secret, signing_input.as_bytes());
        let encoded_sig = base64url_encode(&signature);
        signing_input.push('.');
        signing_input.push_str(&encoded_sig);
        Ok(signing_input)
    }

    /// Signs a compact HS256 JWT carrying only `{"iat": now, "exp": now + ttl}`.
    ///
    /// Produces the same wire format as PHP's `(new \Ahc\Jwt\JWT($secret, 'HS256', $ttl))->encode([])`.
    /// Fails with [`Error::InvalidArgument`] when `ttl` is zero or `now + ttl` overflows.
    pub fn sign_with_ttl(&self, ttl: u64, now: u64) -> Result<String, Error> {
        if ttl == 0 {
            return Err(Error::InvalidArgument("Token duration must be greater than zero".into()));
        }
        let exp = now.checked_add(ttl).ok_or_else(|| Error::InvalidArgument("Token expiration overflow".into()))?;
        #[derive(Serialize)]
        struct TtlClaims {
            iat: u64,
            exp: u64,
        }
        self.sign(&TtlClaims { iat: now, exp })
    }

    /// Verifies a compact HS256 JWT at `now` (Unix seconds) with `leeway` seconds
    /// of clock skew, and deserializes its claims into `T`.
    ///
    /// Checks:
    /// - three dot-separated segments
    /// - header is a JSON object with `alg == "HS256"`
    /// - HMAC-SHA256 signature matches in constant time
    /// - `nbf` (if present): `now + leeway >= nbf`
    /// - `iat` (if present): `now + leeway >= iat`
    /// - `exp` (required): `now < exp + leeway`
    ///
    /// Fails with [`Error::InvalidArgument`] when `leeway` is negative, or
    /// [`Error::Verification`] on any token, signature, claim, or deserialization failure.
    pub fn verify<T: DeserializeOwned>(&self, token: &str, now: i64, leeway: i64) -> Result<T, Error> {
        if leeway < 0 {
            return Err(Error::InvalidArgument("Leeway cannot be negative".into()));
        }
        let mut parts = token.as_bytes().split(|b| *b == b'.');
        let (Some(encoded_header), Some(encoded_claims), Some(encoded_signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(Error::Verification("Token must have three segments".into()));
        };

        let header = decode_json_object(encoded_header, "Header")?;
        if header.get(Header::Algorithm.as_str()).and_then(serde_json::Value::as_str) != Some("HS256") {
            return Err(Error::Verification("Unexpected token algorithm".into()));
        }

        let signature = base64url_decode(encoded_signature)
            .ok_or_else(|| Error::Verification("Signature is not valid base64url".into()))?;
        let signing_input = &token.as_bytes()[..encoded_header.len() + 1 + encoded_claims.len()];
        let expected = hs256(&self.secret, signing_input);
        if !crate::hash_equals(&expected, &signature) {
            return Err(Error::Verification("Signature verification failed".into()));
        }

        let claims = decode_json_object(encoded_claims, "Claims")?;
        let now_i128 = i128::from(now);
        let leeway_i128 = i128::from(leeway);
        let skewed = now_i128 + leeway_i128;

        if let Some(nbf) = claim_timestamp(&claims, Claim::NotBefore.as_str())?
            && skewed < nbf
        {
            return Err(Error::Verification("Token is not yet valid".into()));
        }
        if let Some(iat) = claim_timestamp(&claims, Claim::IssuedAt.as_str())?
            && skewed < iat
        {
            return Err(Error::Verification("Token was issued in the future".into()));
        }
        let exp = claim_timestamp(&claims, Claim::Expiration.as_str())?
            .ok_or_else(|| Error::Verification("Token is missing the \"exp\" claim".into()))?;
        if now_i128 >= exp + leeway_i128 {
            return Err(Error::Verification("Token has expired".into()));
        }

        serde_json::from_value(serde_json::Value::Object(claims))
            .map_err(|e| Error::Verification(format!("Claims could not be decoded: {e}")))
    }
}

fn decode_json_object(segment: &[u8], label: &str) -> Result<serde_json::Map<String, serde_json::Value>, Error> {
    let decoded =
        base64url_decode(segment).ok_or_else(|| Error::Verification(format!("{label} is not valid base64url")))?;
    let value: serde_json::Value =
        serde_json::from_slice(&decoded).map_err(|_| Error::Verification(format!("{label} is not valid JSON")))?;
    match value {
        serde_json::Value::Object(map) => Ok(map),
        _ => Err(Error::Verification(format!("{label} must be a JSON object"))),
    }
}

fn claim_timestamp(map: &serde_json::Map<String, serde_json::Value>, name: &str) -> Result<Option<i128>, Error> {
    let Some(val) = map.get(name) else {
        return Ok(None);
    };
    match val {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Some(i128::from(i)))
            } else if let Some(u) = n.as_u64() {
                Ok(Some(i128::from(u)))
            } else if let Some(f) = n.as_f64()
                && f.is_finite()
                && f >= (i64::MIN as f64)
                && f <= (i64::MAX as f64)
            {
                Ok(Some(f as i128))
            } else {
                Err(Error::Verification(format!("Invalid \"{name}\" claim")))
            }
        }
        _ => Err(Error::Verification(format!("Invalid \"{name}\" claim"))),
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::{HS256_HEADER, Hs256};
    use crate::Error;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct BareClaims {
        iat: u64,
        exp: u64,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct CustomClaims {
        iat: u64,
        exp: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        nbf: Option<u64>,
        project: String,
        role: String,
    }

    #[test]
    fn new_rejects_empty_or_zero_secret() {
        assert_eq!(Hs256::new(b""), Err(Error::Exception("A signing secret is required".into())));
        assert_eq!(Hs256::new(b"0"), Err(Error::Exception("A signing secret is required".into())));
        assert!(Hs256::new(b"secret").is_ok());
    }

    #[test]
    fn sign_with_ttl_matches_ahc_jwt_wire_format() {
        let jwt = Hs256::new(b"test-secret-key").unwrap();
        let token = jwt.sign_with_ttl(60, 1_700_000_000).unwrap();
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], HS256_HEADER);
        assert_eq!(parts[1], "eyJpYXQiOjE3MDAwMDAwMDAsImV4cCI6MTcwMDAwMDA2MH0");
        // Verify exact signature round-trip.
        let claims: BareClaims = jwt.verify(&token, 1_700_000_030, 0).unwrap();
        assert_eq!(claims, BareClaims { iat: 1_700_000_000, exp: 1_700_000_060 });
    }

    #[test]
    fn sign_with_ttl_rejects_zero_or_overflow() {
        let jwt = Hs256::new(b"secret").unwrap();
        assert!(matches!(jwt.sign_with_ttl(0, 1_000), Err(Error::InvalidArgument(_))));
        assert!(matches!(jwt.sign_with_ttl(10, u64::MAX), Err(Error::InvalidArgument(_))));
    }

    #[test]
    fn sign_and_verify_custom_claims() {
        let jwt = Hs256::new(b"secret").unwrap();
        let input =
            CustomClaims { iat: 1_000, exp: 1_100, nbf: Some(1_010), project: "proj-1".into(), role: "admin".into() };
        let token = jwt.sign(&input).unwrap();
        let decoded: CustomClaims = jwt.verify(&token, 1_050, 0).unwrap();
        assert_eq!(decoded, input);
    }

    #[test]
    fn sign_rejects_non_object_claims() {
        let jwt = Hs256::new(b"secret").unwrap();
        assert!(matches!(jwt.sign(&vec![1, 2, 3]), Err(Error::InvalidArgument(_))));
        assert!(matches!(jwt.sign(&"plain-string"), Err(Error::InvalidArgument(_))));
        assert!(matches!(jwt.sign(&42u64), Err(Error::InvalidArgument(_))));
    }

    #[test]
    fn verify_rejects_wrong_secret_tampered_payload_and_bad_segments() {
        let signer = Hs256::new(b"secret-a").unwrap();
        let other = Hs256::new(b"secret-b").unwrap();
        let token = signer.sign_with_ttl(60, 1_000).unwrap();

        assert_eq!(
            other.verify::<BareClaims>(&token, 1_010, 0),
            Err(Error::Verification("Signature verification failed".into()))
        );

        let parts: Vec<&str> = token.split('.').collect();
        let tampered = format!("{}.{}.{}", parts[0], "eyJpYXQiOjEwMDAsImV4cCI6OTk5OX0", parts[2]);
        assert_eq!(
            signer.verify::<BareClaims>(&tampered, 1_010, 0),
            Err(Error::Verification("Signature verification failed".into()))
        );

        assert_eq!(
            signer.verify::<BareClaims>("only.two", 1_010, 0),
            Err(Error::Verification("Token must have three segments".into()))
        );
        assert_eq!(
            signer.verify::<BareClaims>("a.b.c.d", 1_010, 0),
            Err(Error::Verification("Token must have three segments".into()))
        );
    }

    #[test]
    fn verify_rejects_unexpected_algorithm() {
        let jwt = Hs256::new(b"secret").unwrap();
        // {"typ":"JWT","alg":"none"}
        let header = "eyJ0eXAiOiJKV1QiLCJhbGciOiJub25lIn0";
        let payload = "eyJpYXQiOjEwMDAsImV4cCI6MTA2MH0";
        let input = format!("{header}.{payload}");
        let sig = crate::jwt::base64url_encode(&crate::jwt::hs256(b"secret", input.as_bytes()));
        let token = format!("{input}.{sig}");
        assert_eq!(
            jwt.verify::<BareClaims>(&token, 1_010, 0),
            Err(Error::Verification("Unexpected token algorithm".into()))
        );
    }

    #[test]
    fn verify_enforces_exp_nbf_iat_and_leeway() {
        let jwt = Hs256::new(b"secret").unwrap();
        let token = jwt
            .sign(&CustomClaims { iat: 1_000, exp: 1_060, nbf: Some(1_010), project: "p".into(), role: "r".into() })
            .unwrap();

        // Negative leeway rejected.
        assert_eq!(
            jwt.verify::<CustomClaims>(&token, 1_020, -1),
            Err(Error::InvalidArgument("Leeway cannot be negative".into()))
        );
        // Before nbf without leeway.
        assert_eq!(
            jwt.verify::<CustomClaims>(&token, 1_005, 0),
            Err(Error::Verification("Token is not yet valid".into()))
        );
        // Before nbf within leeway.
        assert!(jwt.verify::<CustomClaims>(&token, 1_005, 5).is_ok());
        // Before iat without leeway (using a token without nbf).
        let bare = jwt.sign_with_ttl(60, 1_000).unwrap();
        assert_eq!(
            jwt.verify::<BareClaims>(&bare, 995, 0),
            Err(Error::Verification("Token was issued in the future".into()))
        );
        assert!(jwt.verify::<BareClaims>(&bare, 995, 5).is_ok());
        // At exact expiration without leeway -> expired.
        assert_eq!(jwt.verify::<BareClaims>(&bare, 1_060, 0), Err(Error::Verification("Token has expired".into())));
        // At exact expiration with leeway -> valid.
        assert!(jwt.verify::<BareClaims>(&bare, 1_060, 5).is_ok());
        // At exp + leeway -> expired.
        assert_eq!(jwt.verify::<BareClaims>(&bare, 1_065, 5), Err(Error::Verification("Token has expired".into())));
    }

    #[test]
    fn verify_rejects_missing_or_invalid_exp() {
        let jwt = Hs256::new(b"secret").unwrap();
        let no_exp = jwt.sign(&serde_json::json!({ "sub": "user-1" })).unwrap();
        assert_eq!(
            jwt.verify::<serde_json::Value>(&no_exp, 1_000, 0),
            Err(Error::Verification("Token is missing the \"exp\" claim".into()))
        );

        let bad_exp = jwt.sign(&serde_json::json!({ "exp": "not-a-number" })).unwrap();
        assert_eq!(
            jwt.verify::<serde_json::Value>(&bad_exp, 1_000, 0),
            Err(Error::Verification("Invalid \"exp\" claim".into()))
        );
    }
}
