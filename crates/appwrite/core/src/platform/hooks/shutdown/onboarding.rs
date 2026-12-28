//! Onboarding stages (PHP: `app/controllers/shared/api.php`, the `api`
//! group's shutdown hook that completes the project's onboarding stages;
//! hooks.json `onboarding`).

use php_std::datetime::{DateTime, TzInfo};
use php_std::json::Flags;
use serde_json::{Map, Value};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Kind};

use super::Job;
use crate::auth::KeyType;
use crate::database::project::{ONBOARDING, Project};
use crate::database::{Databases, filters};
use crate::platform::context::Mode;

fn actor_type(key: Option<KeyType>, has_user: bool, mode: Mode) -> &'static str {
    match key {
        Some(KeyType::Account) => "keyAccount",
        Some(KeyType::Organization) => "keyOrganization",
        Some(_) => "keyProject",
        None if has_user => {
            if mode == Mode::Admin {
                "admin"
            } else {
                "user"
            }
        }
        None => "guest",
    }
}

impl crate::platform::ActionContext<'_> {
    /// Update a stage against the project version just read. A concurrent completion wins.
    pub async fn skip_project_stage(&mut self, mut project: Document, method: &str) -> crate::Result<Document> {
        let db = self.platform_db()?;
        let key = self.api_key().filter(|key| key.role == crate::auth::roles::KEYS).map(|key| key.kind);
        let actor = actor_type(key, self.user().is_some(), self.mode());
        let id = project.id().to_owned();
        let skipped = filters::names(filters::PROJECTS_SUBQUERIES);
        for _ in 0..ATTEMPTS {
            let mut stages = Project::from(&project).onboarding.unwrap_or_default();
            if stages.get(method).and_then(|row| row.get("status")).and_then(Value::as_str) == Some("completed") {
                break;
            }
            stages.insert(
                method.to_owned(),
                serde_json::json!({
                    "status":"skipped", "at":Timestamp::now().format(), "actorType":actor
                }),
            );
            let encoded = php_std::json::to_string(&Value::Object(stages), Flags::UNESCAPED_UNICODE)
                .map_err(|_| crate::Error::internal("Could not encode onboarding stages"))?;
            let mut changes = Document::default();
            changes.put("onboarding", utopia_database::Value::from(encoded.as_str()));
            let since = DateTime::new(project.updated_at().unwrap_or("now").as_bytes(), None, &TzInfo::utc())
                .map_err(|_| crate::Error::internal("Invalid project timestamp"))?;
            self.commit();
            let update = db.skip_filters(Some(skipped.as_slice()), db.update_document("projects", &id, changes));
            match db.with_request_timestamp(Some(since), update).await {
                Ok(updated) => {
                    self.forget_local_project(&id);
                    return Ok(updated);
                }
                Err(error) if error.is_a(Kind::Conflict) => {
                    project = db.get_document("projects", &id, Vec::new(), false).await?;
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(project)
    }
}

impl Job {
    /// The stages this request completes, whether its project has them already or not.
    pub(super) fn stages(&self) -> Vec<String> {
        let mut methods: Vec<String> = Vec::new();
        if !self.status.is_success() {
            return methods;
        }
        // The route's SDK method, and the CLI or MCP install named by the
        // client's SDK headers.
        let sdk = self.request.sdk_name.as_str();
        let cli = matches!(sdk, "cli" | "Command Line") || self.request.sdk_language == "cli";
        // A request from the project's own app or server code: the same callers that count
        // towards the project's requests (`network.requests` in the usage hook), so not the
        // Console team.
        let app_request = !self.project.is_console() && !self.privileged;
        if !app_request && self.route.namespace().is_empty() && sdk != "mcp" && !cli {
            return methods;
        }
        let method = format!("{}.{}", self.route.namespace(), self.route.sdk_method());
        if ONBOARDING.contains(&method.as_str()) {
            methods.push(method);
        }
        let install = match sdk {
            "mcp" => Some("mcp.install"),
            _ if cli => Some("cli.install"),
            _ => None,
        };
        if let Some(install) = install.filter(|i| ONBOARDING.contains(i)) {
            methods.push(install.to_owned());
        }
        if app_request && ONBOARDING.contains(&"app.request") {
            methods.push("app.request".to_owned());
        }
        methods
    }

    pub(super) async fn onboarding(&self, methods: Vec<String>) {
        let done = |project: &Project| project.onboarding.is_none() || pending(project, &methods).is_empty();
        if methods.is_empty() || (!self.project.is_console() && done(&self.project)) {
            return;
        }
        let Ok(db) = self.state.databases.platform(Databases::unchecked()) else { return };
        Databases::scope(&db, &self.scope);
        // A console route acts on the project named in its path.
        let project = if self.project.is_console() {
            let Some((_, id)) = self.params.iter().find(|(name, id)| name == "projectId" && !id.is_empty()) else {
                return;
            };
            match self.state.projects.get(&db, id).await {
                Ok(Some(project)) if !done(&project) => project,
                _ => return,
            }
        } else {
            self.project.clone()
        };
        let actor_type = actor_type(self.key_kind, self.has_user, self.mode);
        let at = Timestamp::now().format();
        let state = self.state.clone();
        let lock_key = format!("lock:platform:{}:onboarding", project.sequence);
        let _ = self
            .state
            .lock
            .try_with_key(&lock_key, async move {
                // The stages are one JSON attribute, written whole. Write only if the project is
                // unchanged since it was read, so a skip or another request's stage written
                // meanwhile is kept: on a conflict, read it again and complete the stages there.
                let mut read = project.document.clone();
                for _ in 0..ATTEMPTS {
                    let current = Project::from(&read);
                    let methods = pending(&current, &methods);
                    let Some(stages) = current.onboarding.filter(|_| !methods.is_empty()) else { return };
                    let Some(encoded) = encode_stages(stages, methods, &at, actor_type) else { return };
                    let mut updates = Document::default();
                    updates.put("onboarding", utopia_database::Value::from(encoded.as_str()));
                    // PHP: `new \DateTime($project->getUpdatedAt() ?? 'now')`. Never without a date, which
                    // would write unguarded.
                    let Some(since) = read
                        .updated_at()
                        .into_iter()
                        .chain(["now"])
                        .find_map(|at| DateTime::new(at.as_bytes(), None, &TzInfo::utc()).ok())
                    else {
                        return;
                    };
                    let skipped = filters::names(filters::PROJECTS_SUBQUERIES);
                    let write =
                        db.skip_filters(Some(skipped.as_slice()), db.update_document("projects", &project.id, updates));
                    match db.with_request_timestamp(Some(since), write).await {
                        Ok(_) => return state.projects.forget(&project.id),
                        Err(error) if error.is_a(Kind::Conflict) => {}
                        // A missing `onboarding` attribute must not break the request.
                        Err(_) => return,
                    }
                    let again = db.get_document("projects", &project.id, Vec::new(), false);
                    let Ok(document) = db.skip_filters(Some(skipped.as_slice()), again).await else { return };
                    read = document;
                }
            })
            .await;
    }
}

/// How often the stages are written before a project that keeps changing is left alone.
const ATTEMPTS: usize = 3;

/// The stages of `methods` that `project` has not completed.
fn pending(project: &Project, methods: &[String]) -> Vec<String> {
    let status = |method: &str| project.onboarding.as_ref()?.get(method)?.get("status")?.as_str();
    methods.iter().filter(|method| status(method) != Some("completed")).cloned().collect()
}

// The json filter passes text through. Skip the update if the stages cannot be encoded.
fn encode_stages(mut stages: Map<String, Value>, methods: Vec<String>, at: &str, actor: &str) -> Option<String> {
    for method in methods {
        let row = serde_json::json!({"status": "completed", "at": at, "actorType": actor});
        stages.insert(method, row);
    }
    php_std::json::to_string(&Value::Object(stages), Flags::UNESCAPED_UNICODE).ok()
}

#[cfg(test)]
mod onboarding_tests {
    #[test]
    fn onboarding_keeps_numeric_entries_and_skips_failed_conversions() {
        use super::Project;
        use utopia_database::value::{Str, list};
        use utopia_database::{Document, Value};

        let mut row = Document::default();
        row.put("onboarding", list(["existing".into()]));
        let stages = Project::from(&row).onboarding.unwrap();
        let encoded = super::encode_stages(stages, vec!["users.create".into()], "now", "user").unwrap();
        let saved: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(saved["0"], "existing");
        assert_eq!(saved["users.create"]["status"], "completed");

        row.put("onboarding", list([Value::Str(Str::copy_from(b"x\xff"))]));
        assert!(Project::from(&row).onboarding.is_none());
    }

    /// The stages match `app/config/onboarding.json`.
    #[test]
    fn stages_follow_the_php_config() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/onboarding.json");
        let source = std::fs::read_to_string(path).expect("onboarding.json");
        let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&source).unwrap();
        let keys: Vec<&str> = map.iter().filter(|(_, v)| v.as_bool() == Some(true)).map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, super::ONBOARDING);
    }
}
