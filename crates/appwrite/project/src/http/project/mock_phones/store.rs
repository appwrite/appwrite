//! What the mock phone routes share: the list in the project's `auths.mockNumbers`.
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::value::{Array, list};
use utopia_database::{Document, Value};

use crate::model::mock_phones::{PHONE, text};

const KEY: &str = "mockNumbers";

/// The project's mock numbers, in the order they were added.
pub(super) fn all(project: &Document) -> Vec<Array> {
    let Some(Value::Array(auths) | Value::Object(auths)) = project.get("auths") else {
        return Vec::new();
    };
    let Some(Value::Array(numbers) | Value::Object(numbers)) = auths.get_str(KEY) else {
        return Vec::new();
    };

    let entry = |number: &Value| match number {
        Value::Array(entry) | Value::Object(entry) => Some(entry.clone()),
        _ => None,
    };
    numbers.values().filter_map(entry).collect()
}

pub(super) fn position(numbers: &[Array], phone: &str) -> Result<usize> {
    let position = numbers.iter().position(|number| text(number, PHONE) == phone);
    position.ok_or_else(|| Error::new(ErrorType::MockNumberNotFound))
}

/// Change the list as it is stored now, so that concurrent changes are kept.
pub(super) async fn change<T: Send>(
    ctx: &mut ActionContext<'_>,
    phone: &str,
    change: impl Fn(&mut Vec<Array>) -> Result<T> + Send + Sync,
) -> Result<T> {
    let updates = |project: &Document| {
        let mut numbers = all(project);
        let result = change(&mut numbers)?;

        let mut auths = match project.get("auths") {
            Some(Value::Array(auths) | Value::Object(auths)) => auths.clone(),
            _ => Array::default(),
        };
        auths.set(KEY.into(), list(numbers.into_iter().map(Value::Array)));
        let mut updates = Document::default();
        updates.put("auths", Value::Array(auths));

        Ok((updates, result))
    };
    let (_, result) = ctx.change_project(updates).await?;
    ctx.event_param("number", phone);
    ctx.events().audit_resource = Some(format!("project.mock-phone/{phone}"));

    Ok(result)
}
