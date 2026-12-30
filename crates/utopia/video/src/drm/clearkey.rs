//! Clear Key: the key handed over in the clear.

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};

use super::{Drm, Policy, bytes, serves};
use crate::{Error, Protection, Result, System};

/// Answers a Clear Key request with the key itself, as the W3C's Encrypted Media
/// Extensions define it. Nothing is asked of anyone and nothing stops a viewer
/// from keeping the key: it is for testing a player, never for content that is
/// worth protecting.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClearKey;

#[async_trait]
impl Drm for ClearKey {
    fn name(&self) -> &'static str {
        "clearkey"
    }

    fn systems(&self) -> Vec<System> {
        vec![System::ClearKey]
    }

    async fn license(
        &self,
        system: System,
        challenge: &[u8],
        protection: &Protection,
        _policy: Option<&Policy>,
    ) -> Result<Vec<u8>> {
        serves(self, system, protection)?;
        let request: Value =
            serde_json::from_slice(challenge).map_err(|_| Error::input("A Clear Key request has to be JSON"))?;
        let key = protection.key();
        let kid = URL_SAFE_NO_PAD.encode(bytes(key.id()));
        let asked = request.get("kids").and_then(Value::as_array).is_some_and(|kids| kids.contains(&json!(kid)));
        if !asked {
            return Err(Error::input("The Clear Key request does not name this video's key"));
        }
        let answer = json!({
            "keys": [{ "kty": "oct", "kid": kid, "k": URL_SAFE_NO_PAD.encode(bytes(key.value())) }],
            "type": "temporary",
        });
        Ok(answer.to_string().into_bytes())
    }
}
