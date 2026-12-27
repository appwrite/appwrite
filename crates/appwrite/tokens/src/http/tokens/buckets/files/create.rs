use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/tokens/buckets/:bucketId/files/:fileId",
    namespace: "tokens", name: "createFileToken", sdk: "createFileToken",
    scopes: &["tokens.write"], event: Some("tokens.[tokenId].create"),
    audit: Some(Audit { event: "token.create", resource: "token/{response.$id}" }),
    groups: &[Group::Api, Group::Token], labels: Labels { usage_resource: FILE_PATH, ..WRITE },
    summary: "Create file token",
    description: "Create a new token. A token is linked to a file. Token can be passed as a request URL search parameter.",
    group: "files", auth: AUTH, params: Create, responses: &[(201, "resourceToken")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Create) -> Result<Reply> {
    use utopia_database::{PermissionType, Value};
    let db = ctx.db()?;
    let source = super::File::load(ctx, &db, &params.bucket_id, &params.file_id).await?;
    source.require_update(&db)?;
    let row = Document::from_pairs([
        ("$id", Value::from(utopia_database::id::unique()?.as_str())),
        ("secret", Value::from(appwrite_core::auth::proofs::token(128)?.as_str())),
        ("resourceId", Value::from(format!("{}:{}", params.bucket_id, params.file_id).as_str())),
        ("resourceInternalId", Value::from(source.internal_id().as_str())),
        ("resourceType", Value::from("files")),
        ("expire", params.expire.as_deref().map_or(Value::Null, Value::from)),
    ])?;
    ctx.commit();
    let token = db.create_document(COLLECTION, row).await?;
    ctx.event_param("bucketId", source.bucket.id());
    ctx.event_param("fileId", source.file.id());
    ctx.event_param("tokenId", token.id());
    ctx.events().bucket = Some(Box::new(appwrite_core::event::BucketContext {
        read: source.bucket.roles(PermissionType::Read)?,
        file_security: source.security,
    }));
    Ok(ctx.created(&Token::render(ctx, &token)?))
}
