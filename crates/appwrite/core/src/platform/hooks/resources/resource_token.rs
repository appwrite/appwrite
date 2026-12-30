//! The `resourceToken` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('resourceToken'`): the file a resource token grants, read
//! by the `api` group's context hook.

use serde_json::Value;
use utopia_database::Document;
use utopia_database::datetime::Timestamp;

use crate::Result;
use crate::database::documents::Attributes;
use crate::error::{Error, ErrorType};
use crate::platform::context::Context;

/// `APP_RESOURCE_TOKEN_ACCESS`.
const RESOURCE_TOKEN_ACCESS: i64 = 24 * 60 * 60;
/// `RESOURCE_TOKEN_MAX_AGE` and `RESOURCE_TOKEN_LEEWAY`.
pub(in crate::platform) const RESOURCE_TOKEN_MAX_AGE: i64 = 86_400 * 365 * 10;
const RESOURCE_TOKEN_LEEWAY: i64 = 10;

/// The file a resource token grants (the `resourceToken` resource).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceToken {
    pub bucket_id: String,
    pub file_id: String,
    pub bucket_internal_id: String,
    pub file_internal_id: String,
}

/// The `resourceToken` resource: the file a `token` parameter (a resource
/// token's JWT) grants, refreshing the token's `accessedAt` once a day.
pub(in crate::platform) async fn resource_token(context: &mut Context) -> Result<Option<ResourceToken>> {
    let Some(Value::String(jwt)) = context.request.params().get("token").cloned() else { return Ok(None) };
    if jwt.is_empty() || !context.project_found {
        return Ok(None);
    }
    let Ok(claims) = crate::auth::jwt::decode_accepted(
        &context.state.config.signing_keys,
        &jwt,
        RESOURCE_TOKEN_MAX_AGE,
        RESOURCE_TOKEN_LEEWAY,
    ) else {
        return Ok(None);
    };
    let token_id = match claims.get("tokenId") {
        Some(Value::String(s)) if !s.is_empty() && s != "0" => s.clone(),
        _ => return Ok(stateless_file_token(&claims, &context.project.id)),
    };
    // The console has no resource tokens of its own: a request without a project grants no file.
    if context.project.is_console() {
        return Ok(None);
    }
    let db = context.db()?;
    let authorization = db.authorization();
    let token = authorization.skip(db.get_document("resourceTokens", &token_id, Vec::new(), false)).await?;
    if token.is_empty() {
        return Ok(None);
    }
    let now = Timestamp::now();
    if token.datetime("expire").is_some_and(|expire| expire < now) {
        return Ok(None);
    }
    if token.string_or_empty("resourceType") != "files" {
        return Err(Error::new(ErrorType::TokenResourceTypeInvalid));
    }
    let sequences = token.string_or_empty("resourceInternalId");
    let ids = token.string_or_empty("resourceId");
    let (Some((bucket_internal_id, file_internal_id)), Some((bucket_id, file_id))) = (two(&sequences), two(&ids))
    else {
        return Ok(None);
    };
    if !context.state.is_shadow()
        && token.datetime("accessedAt").is_none_or(|at| at < now.add_seconds(-RESOURCE_TOKEN_ACCESS))
    {
        let mut updates = Document::default();
        updates.put("accessedAt", now.into());
        if let Err(error) = authorization.skip(db.update_document("resourceTokens", token.id(), updates)).await {
            tracing::warn!(kind = ?error.kind(), "resource token access update failed");
        }
    }
    Ok(Some(ResourceToken {
        bucket_id: bucket_id.to_owned(),
        file_id: file_id.to_owned(),
        bucket_internal_id: bucket_internal_id.to_owned(),
        file_internal_id: file_internal_id.to_owned(),
    }))
}

/// Stateless file token minted by internal callers (push notification images, data exports)
/// without a `resourceTokens` database row. Requires an explicit `exp` claim (already verified
/// unexpired by `decode_accepted`), `resourceType == "files"`, and `projectId == project_id`.
fn stateless_file_token(claims: &serde_json::Map<String, Value>, project_id: &str) -> Option<ResourceToken> {
    if claims.get("resourceType").and_then(Value::as_str) != Some("files") {
        return None;
    }
    if claims.get("projectId").and_then(Value::as_str) != Some(project_id) {
        return None;
    }
    claims.get("exp").and_then(Value::as_i64)?;
    let str_claim = |key: &str| claims.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned);
    Some(ResourceToken {
        bucket_id: str_claim("bucketId")?,
        file_id: str_claim("fileId")?,
        bucket_internal_id: str_claim("bucketInternalId")?,
        file_internal_id: str_claim("fileInternalId")?,
    })
}

/// `explode(':', $value)` of exactly two parts.
fn two(value: &str) -> Option<(&str, &str)> {
    let mut parts = value.split(':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(a), Some(b), None) => Some((a, b)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_claims() -> serde_json::Map<String, Value> {
        let mut claims = serde_json::Map::new();
        claims.insert("resourceType".into(), "files".into());
        claims.insert("projectId".into(), "p1".into());
        claims.insert("bucketId".into(), "b1".into());
        claims.insert("fileId".into(), "f1".into());
        claims.insert("bucketInternalId".into(), "1".into());
        claims.insert("fileInternalId".into(), "42".into());
        claims.insert("exp".into(), 2_000_000_000_i64.into());
        claims
    }

    #[test]
    fn two_parts_only() {
        assert_eq!(two("a:b"), Some(("a", "b")));
        assert_eq!(two("a"), None);
        assert_eq!(two("a:b:c"), None);
        assert_eq!(two(":"), Some(("", "")));
    }

    #[test]
    fn stateless_file_token_validates_all_claims() {
        assert_eq!(
            stateless_file_token(&valid_claims(), "p1"),
            Some(ResourceToken {
                bucket_id: "b1".into(),
                file_id: "f1".into(),
                bucket_internal_id: "1".into(),
                file_internal_id: "42".into(),
            })
        );
        // Wrong project is rejected.
        assert_eq!(stateless_file_token(&valid_claims(), "other"), None);
        // Wrong resourceType is rejected.
        let mut wrong_type = valid_claims();
        wrong_type.insert("resourceType".into(), "buckets".into());
        assert_eq!(stateless_file_token(&wrong_type, "p1"), None);
        // Missing or non-integer exp is rejected.
        let mut no_exp = valid_claims();
        no_exp.remove("exp");
        assert_eq!(stateless_file_token(&no_exp, "p1"), None);
        let mut str_exp = valid_claims();
        str_exp.insert("exp".into(), "2000000000".into());
        assert_eq!(stateless_file_token(&str_exp, "p1"), None);
        // Any missing or empty required identifier is rejected.
        for key in ["bucketId", "fileId", "bucketInternalId", "fileInternalId"] {
            let mut missing = valid_claims();
            missing.remove(key);
            assert_eq!(stateless_file_token(&missing, "p1"), None, "missing {key}");
            let mut empty = valid_claims();
            empty.insert(key.into(), "".into());
            assert_eq!(stateless_file_token(&empty, "p1"), None, "empty {key}");
        }
    }
}
