use crate::Error;
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use php_std::json::{self, Flags};
use ring::{
    rand::SystemRandom,
    signature::{self, EcdsaKeyPair, RsaKeyPair},
};
use serde_json::{Value, json};

fn pem(key: &str) -> Result<Vec<u8>, Error> {
    let encoded = key.lines().map(str::trim).filter(|line| !line.starts_with("-----")).collect::<String>();
    STANDARD.decode(encoded).map_err(|_| Error::Configuration)
}

fn segment(value: &Value) -> Result<String, Error> {
    Ok(URL_SAFE_NO_PAD.encode(json::to_vec(value, Flags::UNESCAPED_SLASHES).map_err(|_| Error::Request)?))
}

pub(super) fn apple(key: &str, kid: &str, team: &str, now: i64) -> Result<String, Error> {
    let header = segment(&json!({"typ":"JWT","alg":"ES256","kid":kid}))?;
    let claims = segment(&json!({"iss":team,"iat":now,"exp":now+3600}))?;
    let input = format!("{header}.{claims}");
    let rng = SystemRandom::new();
    let pair = EcdsaKeyPair::from_pkcs8(&signature::ECDSA_P256_SHA256_FIXED_SIGNING, &pem(key)?, &rng)
        .map_err(|_| Error::Configuration)?;
    let signature = pair.sign(&rng, input.as_bytes()).map_err(|_| Error::Configuration)?;
    Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref())))
}

pub(super) fn google(key: &str, email: &str, now: i64) -> Result<String, Error> {
    let header = segment(&json!({"typ":"JWT","alg":"RS256"}))?;
    let claims = segment(&json!({"iss":email,"exp":now+3600,"iat":now-60,
        "scope":"https://www.googleapis.com/auth/firebase.messaging","aud":super::TOKEN_URL}))?;
    let input = format!("{header}.{claims}");
    let der = pem(key)?;
    let pair =
        RsaKeyPair::from_pkcs8(&der).or_else(|_| RsaKeyPair::from_der(&der)).map_err(|_| Error::Configuration)?;
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(&signature::RSA_PKCS1_SHA256, &SystemRandom::new(), input.as_bytes(), &mut signature)
        .map_err(|_| Error::Configuration)?;
    Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}
