//! The write the auth methods, services and protocols share.
use appwrite_core::Result;
use appwrite_core::platform::ActionContext;
use utopia_database::{Document, Value};

/// Store one entry of the project's map `attribute` and keep the others.
pub(super) async fn switch(
    ctx: &mut ActionContext<'_>,
    attribute: &'static str,
    key: &str,
    enabled: bool,
) -> Result<Document> {
    let change = |project: &Document| {
        let mut fields = match project.get(attribute) {
            Some(Value::Array(fields) | Value::Object(fields)) => fields.clone(),
            _ => Default::default(),
        };
        fields.insert(key.into(), Value::from(enabled));

        let mut updates = Document::default();
        updates.put(attribute, Value::Array(fields));
        Ok((updates, ()))
    };

    Ok(ctx.change_project(change).await?.0)
}
