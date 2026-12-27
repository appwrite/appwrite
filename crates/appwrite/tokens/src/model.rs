use appwrite_core::auth::jwt;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{ActionContext, RESOURCE_TOKEN_MAX_AGE};
use appwrite_core::response::dt;
use appwrite_core::{Error, ErrorType, Result};
use serde::Serialize;
use serde_json::Map;
use utopia_database::Document;

#[derive(Serialize)]
pub(crate) struct TokenList {
    pub total: i64,
    pub tokens: Vec<Token>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Token {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    resource_id: String,
    resource_type: String,
    expire: String,
    secret: String,
    accessed_at: String,
}

impl Token {
    pub fn render(ctx: &ActionContext<'_>, row: &Document) -> Result<Self> {
        let created = row.datetime("$createdAt").ok_or_else(|| Error::new(ErrorType::GeneralServerError))?;
        let expire = row.datetime("expire");
        if expire.is_none() && !matches!(row.get("expire"), None | Some(utopia_database::Value::Null)) {
            return Err(Error::new(ErrorType::GeneralServerError));
        }
        let resource_id = row.string_or_empty("resourceId");
        let resource_type = row.string_or_empty("resourceType");
        let mut claims = Map::new();
        claims.insert("tokenId".into(), row.id().into());
        claims.insert("resourceId".into(), resource_id.as_str().into());
        claims.insert("resourceType".into(), resource_type.as_str().into());
        claims.insert("resourceInternalId".into(), row.string_or_empty("resourceInternalId").into());
        claims.insert("iat".into(), created.unix().into());
        if let Some(at) = &expire {
            claims.insert("exp".into(), at.unix().into());
        }
        Ok(Self {
            id: row.id().to_owned(),
            created_at: created.format_tz(),
            resource_id,
            resource_type,
            expire: dt(&expire),
            secret: jwt::encode(&ctx.config().signing_key, claims, RESOURCE_TOKEN_MAX_AGE),
            accessed_at: dt(&row.datetime("accessedAt")),
        })
    }
}
