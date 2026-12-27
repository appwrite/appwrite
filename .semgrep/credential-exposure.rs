fn logs(user: &User, token: &Token, secret: &str) {
    // ruleid: rust.appwrite.credential-exposure
    tracing::warn!(secret, "sign-in failed");
    // ruleid: rust.appwrite.credential-exposure
    tracing::info!(user = %user.id, hash = %user.password, "password checked");
    // ruleid: rust.appwrite.credential-exposure
    tracing::error!(
        error = %error,
        access_token = %session.access_token.as_deref().unwrap_or(""),
        "refresh failed"
    );
    // ruleid: rust.appwrite.credential-exposure
    tracing::warn!(user = %name(&user.id), session = ?Some(secret), "sign-in failed");
    // ruleid: rust.appwrite.credential-exposure
    tracing::debug!("signed in with {secret}");
    // ruleid: rust.appwrite.credential-exposure
    println!("token: {}", stored.secret);
    // ruleid: rust.appwrite.credential-exposure
    dbg!(&token);

    // ok: rust.appwrite.credential-exposure
    tracing::warn!("the geo service has no secret: every IP is unknown");
    // ok: rust.appwrite.credential-exposure
    tracing::warn!(kind = ?error.kind(), "resource token access update failed");
    // ok: rust.appwrite.credential-exposure
    tracing::warn!(token = %token.id, has_secret = !secret.is_empty(), "sign-in failed");
    // ok: rust.appwrite.credential-exposure
    tracing::info!(token_id, "token created");
    // ok: rust.appwrite.credential-exposure
    let client = client.inspect_err(|_| tracing::warn!("the endpoint is invalid")).map(|client| client.with_token(secret));
    // ok: rust.appwrite.credential-exposure
    let header = format!("Bearer {}", token.secret);
}

impl Serialize for UserModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // ruleid: rust.appwrite.credential-exposure
        map.serialize_entry("password", &user.password)?;
        // ruleid: rust.appwrite.credential-exposure
        map.serialize_entry("secret", s(&device.secret))?;
        if render.hide_credentials {
            // ok: rust.appwrite.credential-exposure
            map.serialize_entry("hash", &user.hash.as_ref().map(|_| ""))?;
        } else {
            // ok: rust.appwrite.credential-exposure
            map.serialize_entry("hash", &user.hash)?;
        }
        if render.hide_credentials {
            // ruleid: rust.appwrite.credential-exposure
            map.serialize_entry("hashOptions", &user.hash_options)?;
        } else {
            map.serialize_entry("status", &user.status)?;
        }
        if self.render.sensitive {
            // ok: rust.appwrite.credential-exposure
            map.serialize_entry("secret", &token.secret)?;
        } else {
            // ruleid: rust.appwrite.credential-exposure
            map.serialize_entry("jwt", &token.jwt)?;
        }
        // ok: rust.appwrite.credential-exposure
        map.serialize_entry("secret", if self.render.sensitive { s(&device.secret) } else { "" })?;
        // ok: rust.appwrite.credential-exposure
        map.serialize_entry("providerAccessToken", credential(&session.provider_access_token))?;
        // ok: rust.appwrite.credential-exposure
        map.serialize_entry("passwordUpdate", &user.password_update)?;
        map.end()
    }
}

pub static WEBHOOK: Model = Model {
    kind: Kind::Webhook,
    list_key: "webhooks",
    rules: &[
        string("$id", ""),
        // ruleid: rust.appwrite.credential-exposure
        string("secret", ""),
        // ruleid: rust.appwrite.credential-exposure
        optional(rule("authPassword", "string", Default::Str(""))),
        // ok: rust.appwrite.credential-exposure
        sensitive(string("clientSecret", "")),
        // ok: rust.appwrite.credential-exposure
        string("providerCommitHash", ""),
    ],
    filter: unfiltered,
};
