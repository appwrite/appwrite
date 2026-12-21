//! The public onboarding list follows the configured order, including pending stages.
use appwrite_core::database::project::ONBOARDING;
use serde::Serialize;
use serde_json::Value;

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
    at: &'a str,
    actor_type: &'a str,
}

impl<'a> StageList<'a> {
    pub(crate) fn new(onboarding: Option<&'a Value>) -> Self {
        let stages = ONBOARDING
            .iter()
            .map(|&method| {
                let row = onboarding.and_then(|map| map.get(method));
                let field = |key: &str| row.and_then(|entry| entry.get(key)).and_then(Value::as_str);
                Stage {
                    id: method,
                    sdk: method,
                    status: field("status").unwrap_or("pending"),
                    at: field("at").unwrap_or_default(),
                    actor_type: field("actorType").unwrap_or_default(),
                }
            })
            .collect();
        Self { stages }
    }
}
