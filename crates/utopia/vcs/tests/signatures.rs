//! What Origin and Entire sign: `OriginTest`'s and `EntireTest`'s webhook and receipt cases, ported.

use std::sync::Arc;

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use php_std::encoding::{base64_encode, bin2hex};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use utopia_cache::{Cache, None as NoCache};
use utopia_vcs::{Adapter, Entire, Origin};

const PLUGIN: &str = "appwrite";
const AUDIENCE: &str = "https://appwrite.test";

fn key(seed: u8) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
}

fn base64url(data: &[u8]) -> String {
    base64_encode(data).replace('+', "-").replace('/', "_").trim_end_matches('=').to_owned()
}

fn public(key: &Ed25519KeyPair) -> String {
    base64url(key.public_key().as_ref())
}

/// The public key as an SPKI PEM.
fn pem(key: &Ed25519KeyPair) -> String {
    let mut der = b"\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00".to_vec();
    der.extend_from_slice(key.public_key().as_ref());
    format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", base64_encode(&der))
}

fn jwt(key: &Ed25519KeyPair, header: &Json, claims: &Json) -> String {
    let input = format!("{}.{}", base64url(header.to_string().as_bytes()), base64url(claims.to_string().as_bytes()));
    format!("{input}.{}", base64url(key.sign(input.as_bytes()).as_ref()))
}

/// `value` with some fields replaced.
fn with(value: &Json, fields: Json) -> Json {
    let mut value = value.clone();
    value.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    value
}

fn now() -> u64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_secs()
}

fn cache() -> Arc<Cache> {
    Arc::new(Cache::from_dyn(Arc::new(NoCache)))
}

/// An issuer that publishes one key, `k1`.
async fn issuer(key: &Ed25519KeyPair) -> String {
    let body = json!({ "keys": [{ "kty": "OKP", "crv": "Ed25519", "kid": "k1", "x": public(key) }] }).to_string();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let _ = stream.read(&mut [0; 4096]).await;
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    endpoint
}

#[test]
fn origin_accepts_a_delivery_signed_with_its_key_alone() {
    let (origin, signer) = (Origin::new(cache()), key(1));
    let payload = b"msg_1.1700000000.{}";
    let sign = |key: &Ed25519KeyPair| {
        format!("v1ed,{}", base64_encode(key.sign(bin2hex(&Sha256::digest(payload)).as_bytes()).as_ref()))
    };
    let (signature, other) = (sign(&signer), sign(&key(2)));
    let valid = |payload: &[u8], signature: &str, key: &str| {
        origin.validate_webhook_event(payload, signature.as_bytes(), key.as_bytes())
    };

    assert!(valid(payload, &signature, &public(&signer)));
    assert!(valid(payload, &signature, &pem(&signer)));
    assert!(valid(payload, &format!("{other}  {signature}"), &public(&signer)), "one of several, while keys rotate");

    assert!(!valid(payload, &other, &public(&signer)));
    assert!(!valid(b"msg_1.1700000000.{} ", &signature, &public(&signer)));
    assert!(!valid(payload, signature.trim_start_matches("v1ed,"), &public(&signer)));
    assert!(!valid(payload, "not-the-signature", &public(&signer)));
    assert!(!valid(payload, "", &public(&signer)));
    assert!(!valid(payload, &signature, ""));
}

#[test]
fn entire_accepts_a_delivery_token_for_its_body_alone() {
    let (entire, signer) = (Entire::new(cache()), key(1));
    let payload = b"{}";
    let header = json!({ "alg": "EdDSA", "kid": "k1", "typ": "JWT" });
    let claims = json!({ "body_sha256": base64url(&Sha256::digest(payload)), "iat": now(), "exp": now() + 300 });
    let token = jwt(&signer, &header, &claims);
    let valid = |payload: &[u8], token: &str, key: &str| {
        entire.validate_webhook_event(payload, token.as_bytes(), key.as_bytes())
    };

    assert!(valid(payload, &format!("Bearer {token}"), &public(&signer)));
    assert!(valid(payload, &token, &pem(&signer)));

    assert!(!valid(b"{} ", &token, &public(&signer)));
    for (name, token) in [
        ("another key", jwt(&key(2), &header, &claims)),
        ("another algorithm", jwt(&signer, &with(&header, json!({ "alg": "none" })), &claims)),
        ("expired", jwt(&signer, &header, &with(&claims, json!({ "exp": now() - 300 })))),
        ("never expires", jwt(&signer, &header, &with(&claims, json!({ "exp": null })))),
        ("issued in the future", jwt(&signer, &header, &with(&claims, json!({ "iat": now() + 300 })))),
        ("no body hash", jwt(&signer, &header, &with(&claims, json!({ "body_sha256": null })))),
        ("no signature", format!("{}.", token.rsplit_once('.').unwrap().0)),
        ("not a token", "not-a-token".to_owned()),
    ] {
        assert!(!valid(payload, &token, &public(&signer)), "{name}");
    }
}

#[tokio::test]
async fn origin_verifies_an_installation_receipt() {
    let signer = key(1);
    let endpoint = issuer(&signer).await;
    let origin = Origin::new(cache()).with_endpoint(&endpoint);
    let header = json!({ "alg": "EdDSA", "kid": "k1", "typ": "origin-installation-receipt+jwt" });
    let claims = json!({ "iss": endpoint, "aud": "app_1", "sub": "i_1", "iat": now(), "exp": now() + 300 });

    let receipt = jwt(&signer, &header, &claims);
    let verified = php_std::json::encode(
        &origin.verify_receipt(&receipt, "app_1").await.unwrap(),
        php_std::json::Flags::NONE,
        512,
    );
    assert!(verified.unwrap().contains(r#""sub":"i_1""#));

    assert!(origin.verify_receipt(&receipt, "app_other").await.is_err());
    for (name, receipt) in [
        ("not a JWT", "not-a-jwt".to_owned()),
        ("wrong algorithm", jwt(&signer, &with(&header, json!({ "alg": "HS256" })), &claims)),
        ("wrong token type", jwt(&signer, &with(&header, json!({ "typ": "other+jwt" })), &claims)),
        ("unknown key id", jwt(&signer, &with(&header, json!({ "kid": "k2" })), &claims)),
        ("wrong issuer", jwt(&signer, &header, &with(&claims, json!({ "iss": "https://evil.test" })))),
        ("expired", jwt(&signer, &header, &with(&claims, json!({ "exp": now() - 300 })))),
        ("missing installation id", jwt(&signer, &header, &with(&claims, json!({ "sub": "" })))),
        ("signed by a different key", jwt(&key(2), &header, &claims)),
    ] {
        assert!(origin.verify_receipt(&receipt, "app_1").await.is_err(), "{name}");
    }
}

#[tokio::test]
async fn entire_verifies_an_installation_receipt() {
    let signer = key(1);
    let core = issuer(&signer).await;
    let mut entire = Entire::new(cache());
    entire.set_endpoint(&core);
    entire.set_issuer(AUDIENCE);
    let header = json!({ "alg": "EdDSA", "kid": "k1", "typ": "entire-install-receipt+jwt" });
    let claims = json!({
        "iss": core, "aud": [AUDIENCE], "plugin_id": PLUGIN, "installation_id": "ins_1", "iat": now(), "exp": now() + 300,
    });

    let receipt = jwt(&signer, &header, &claims);
    entire.verify_receipt(&receipt, PLUGIN).await.unwrap();
    entire.verify_receipt(&jwt(&signer, &header, &with(&claims, json!({ "aud": AUDIENCE }))), PLUGIN).await.unwrap();

    assert!(entire.verify_receipt(&receipt, "other-plugin").await.is_err());
    for (name, receipt) in [
        ("not a JWT", "not-a-jwt".to_owned()),
        ("wrong algorithm", jwt(&signer, &with(&header, json!({ "alg": "HS256" })), &claims)),
        ("wrong token type", jwt(&signer, &with(&header, json!({ "typ": "JWT" })), &claims)),
        ("unknown key id", jwt(&signer, &with(&header, json!({ "kid": "k2" })), &claims)),
        ("another audience", jwt(&signer, &header, &with(&claims, json!({ "aud": ["https://other.test"] })))),
        ("issuer not a core", jwt(&signer, &header, &with(&claims, json!({ "iss": "https://evil.test" })))),
        ("expired", jwt(&signer, &header, &with(&claims, json!({ "exp": now() - 300 })))),
        ("missing installation id", jwt(&signer, &header, &with(&claims, json!({ "installation_id": "" })))),
        ("signed by a different key", jwt(&key(2), &header, &claims)),
    ] {
        assert!(entire.verify_receipt(&receipt, PLUGIN).await.is_err(), "{name}");
    }
}

#[test]
fn entire_trusts_its_own_origins_alone() {
    let mut entire = Entire::new(cache());
    for issuer in
        ["https://aws-us-east-2.api.entire.io", "https://aws-eu-central-1.api.entire.io/", "https://entire.io"]
    {
        assert!(entire.is_trusted_issuer(issuer), "{issuer}");
    }
    for issuer in [
        "https://evil.example",
        "https://entire.io.evil.example",
        "https://evilentire.io",
        "http://aws-us-east-2.api.entire.io",
        "https://aws-us-east-2.api.entire.io/cells",
        "",
    ] {
        assert!(!entire.is_trusted_issuer(issuer), "{issuer}");
    }

    assert!(entire.is_trusted_core("https://us.auth.entire.io/"));
    for core in [
        "https://us.console.entire.io",
        "https://aws-us-east-2.api.entire.io",
        "https://eu.auth.entire.io.evil.test",
        "http://localhost:8787",
        "",
    ] {
        assert!(!entire.is_trusted_core(core), "{core}");
    }
    entire.set_endpoint("http://localhost:8787");
    assert!(entire.is_trusted_core("http://localhost:8787"), "a development core configured as the endpoint");
}
