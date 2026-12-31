//! Changes of one map a project stores (`auths`, `services`, `apis`).
use appwrite_core::Result;
use appwrite_core::platform::ActionContext;
use utopia_database::datetime::Timestamp;
use utopia_database::value::Array;
use utopia_database::{Document, Value};

/// Change the project's map `attribute`, read under a lock so that its other entries stay.
pub(super) async fn change(
    ctx: &mut ActionContext<'_>,
    attribute: &'static str,
    change: impl Fn(&mut Array) + Send + Sync,
) -> Result<Document> {
    let updates = |project: &Document| {
        let mut entries = map(project.get(attribute));
        change(&mut entries);

        let mut updates = Document::default();
        updates.put(attribute, Value::Array(entries));
        Ok((updates, ()))
    };

    Ok(ctx.change_project(updates).await?.0)
}

/// Store a cutoff that cannot move backwards if requests overlap or the clock changes.
pub(super) async fn invalidate(ctx: &mut ActionContext<'_>, key: &'static str) -> Result<(Document, String)> {
    ctx.change_project(|project| {
        let mut auths = map(project.get("auths"));
        let previous = auths.get_str(key).and_then(utopia_database::value::as_str).and_then(Timestamp::parse);
        let now = Timestamp::now();
        let cutoff = previous.map_or(now, |previous| previous.max(now)).format_tz();
        auths.set(key.into(), cutoff.as_str().into());

        let mut updates = Document::default();
        updates.put("auths", Value::Array(auths));
        Ok((updates, cutoff))
    })
    .await
}

/// Change a policy, whose settings are in `auths`.
pub(super) async fn change_policy(
    ctx: &mut ActionContext<'_>,
    policy: &'static str,
    set: impl Fn(&mut Array) + Send + Sync,
) -> Result<Document> {
    let project = change(ctx, "auths", set).await?;
    ctx.event_param("projectId", project.id());
    ctx.event_param("policy", policy);

    Ok(project)
}

/// Store a policy's own map under `key`: the defaults, what is stored, then the values given.
pub(super) fn merge(auths: &mut Array, key: &str, defaults: &[(&str, Value)], given: &[(&str, Option<Value>)]) {
    let mut settings = Array::default();
    for (name, value) in defaults {
        settings.set((*name).into(), value.clone());
    }
    for (name, value) in map(auths.get_str(key)).iter() {
        settings.set(name.to_owned(), value.clone());
    }
    for (name, value) in given {
        if let Some(value) = value {
            settings.set((*name).into(), value.clone());
        }
    }

    auths.set(key.into(), Value::Array(settings));
}

fn map(value: Option<&Value>) -> Array {
    match value {
        Some(Value::Array(entries) | Value::Object(entries)) => entries.clone(),
        _ => Array::default(),
    }
}
