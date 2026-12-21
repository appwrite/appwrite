//! The public onboarding list follows the configured order, including pending stages.
use appwrite_core::database::project::ONBOARDING;
use serde::Serialize;
use serde_json::Value;
use std::borrow::Cow;

#[derive(Serialize)]
pub(crate) struct StageList<'a> {
    stages: Vec<Stage<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stage<'a> {
    id: &'static str,
    sdk: &'static str,
    status: &'a str,
    at: Cow<'a, str>,
    actor_type: &'a str,
}

impl<'a> StageList<'a> {
    pub(crate) fn new(onboarding: Option<&'a Value>) -> Self {
        let stages = ONBOARDING
            .iter()
            .map(|&method| {
                let row = onboarding.and_then(|map| map.get(method));
                let field = |key: &str| row.and_then(|entry| entry.get(key)).and_then(Value::as_str);
                let at = field("at").unwrap_or_default();
                // PHP formats stored timestamps but leaves empty and ISO values alone.
                let at = if at.as_bytes().get(10) == Some(&b' ') {
                    Cow::Owned(utopia_database::datetime::format_tz(Some(at)).unwrap_or_default())
                } else {
                    Cow::Borrowed(at)
                };
                Stage {
                    id: method,
                    sdk: method,
                    status: field("status").unwrap_or("pending"),
                    at,
                    actor_type: field("actorType").unwrap_or_default(),
                }
            })
            .collect();
        Self { stages }
    }
}
