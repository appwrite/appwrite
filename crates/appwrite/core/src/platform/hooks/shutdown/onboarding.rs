//! Onboarding stages (PHP: `app/controllers/shared/api.php`, the `api`
//! group's shutdown hook that completes the project's onboarding stages;
//! hooks.json `onboarding`).

use php_std::json::Flags;
use serde_json::{Map, Value};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;

use super::Job;
use crate::auth::KeyType;
use crate::database::{Databases, filters};
use crate::platform::context::Mode;

/// The onboarding stages (`app/config/onboarding.php`).
const ONBOARDING: &[&str] = &[
    "project.createWebPlatform",
    "project.createAndroidPlatform",
    "project.createApplePlatform",
    "project.createWindowsPlatform",
    "project.createLinuxPlatform",
    "project.createKey",
    "organization.createProjectKey",
    "cli.install",
    "mcp.install",
    "app.request",
    "users.create",
    "account.create",
    "account.createAnonymousSession",
    "teams.create",
    "tablesDB.create",
    "tablesDB.createTable",
    "tablesDB.createRow",
    "documentsDB.create",
    "documentsDB.createCollection",
    "documentsDB.createDocument",
    "vectorsDB.create",
    "vectorsDB.createCollection",
    "vectorsDB.createDocument",
    "databases.create",
    "databases.createCollection",
    "databases.createDocument",
    "mysql.create",
    "postgresql.create",
    "mongo.create",
    "storage.createBucket",
    "storage.createFile",
    "functions.create",
    "functions.createDeployment",
    "functions.createTemplateDeployment",
    "functions.createVcsDeployment",
    "functions.updateFunctionDeployment",
    "messaging.createTopic",
    "messaging.createMailgunProvider",
    "messaging.createSendgridProvider",
    "messaging.createSesProvider",
    "messaging.createResendProvider",
    "messaging.createSmtpProvider",
    "messaging.createSMTPProvider",
    "messaging.createBirdEmailProvider",
    "messaging.createMsg91Provider",
    "messaging.createTelesignProvider",
    "messaging.createTextmagicProvider",
    "messaging.createTelnyxProvider",
    "messaging.createTwilioProvider",
    "messaging.createVonageProvider",
    "messaging.createBirdSMSProvider",
    "messaging.createFcmProvider",
    "messaging.createFCMProvider",
    "messaging.createApnsProvider",
    "messaging.createAPNSProvider",
    "sites.create",
    "sites.createDeployment",
    "sites.createTemplateDeployment",
    "sites.createVcsDeployment",
    "sites.updateSiteDeployment",
    "videos.create",
    "project.createVideoProfile",
    "videos.createRendition",
    "videos.createCaption",
    "videos.getTimeline",
    "videos.getHlsManifest",
    "videos.getDashManifest",
    "videos.getCmafHlsManifest",
    "videos.getCmafDashManifest",
    "analytics.createProperty",
    "analytics.createEvent",
    "monitors.createHttpMonitor",
    "monitors.createDnsMonitor",
    "monitors.createTcpMonitor",
    "monitors.createSmtpMonitor",
    "monitors.createUsageMonitor",
    "reviews.createRepository",
    "reviews.updateInstallation",
];

impl Job {
    pub(super) async fn onboarding(&self) {
        if !self.status.is_success() || self.project.is_console() {
            return;
        }
        // The route's SDK method, and the CLI or MCP install named by the
        // client's SDK headers.
        let mut methods: Vec<String> = Vec::new();
        let sdk = self.request.sdk_name.as_str();
        let cli = matches!(sdk, "cli" | "Command Line") || self.request.sdk_language == "cli";
        // A request from the project's own app or server code: the same callers that count
        // towards the project's requests (`network.requests` in the usage hook), so not the
        // Console team.
        let app_request = !self.privileged;
        if !app_request && self.route.namespace().is_empty() && sdk != "mcp" && !cli {
            return;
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
        if methods.is_empty() {
            return;
        }
        let Some(stages) = self.project.onboarding.clone() else { return };
        methods.retain(|m| stages.get(m).and_then(|r| r.get("status")).and_then(Value::as_str) != Some("completed"));
        if methods.is_empty() {
            return;
        }
        let actor_type = match self.key_kind {
            Some(KeyType::Account) => "keyAccount",
            Some(KeyType::Organization) => "keyOrganization",
            Some(_) => "keyProject",
            None if self.has_user => {
                if self.mode == Mode::Admin {
                    "admin"
                } else {
                    "user"
                }
            }
            None => "guest",
        };
        let at = Timestamp::now().format();
        let Some(encoded) = encode_stages(stages, methods, &at, actor_type) else { return };
        let Ok(db) = self.state.databases.platform(Databases::unchecked()) else { return };
        Databases::scope(&db, &self.scope);
        let project = self.project.clone();
        let state = self.state.clone();
        let lock_key = format!("lock:platform:{}:onboarding", project.sequence);
        let _ = self
            .state
            .lock
            .try_with_key(&lock_key, async move {
                let mut updates = Document::default();
                updates.put("onboarding", utopia_database::Value::from(encoded.as_str()));
                let skipped = filters::names(filters::PROJECTS_SUBQUERIES);
                let updated = db
                    .skip_filters(Some(skipped.as_slice()), db.update_document("projects", &project.id, updates))
                    .await;
                // A missing `onboarding` attribute must not break the request.
                if updated.is_ok() {
                    state.projects.forget(&project.id);
                }
            })
            .await;
    }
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
        use crate::database::project::Project;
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

    /// The stages match `app/config/onboarding.php`.
    #[test]
    fn stages_follow_the_php_config() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/onboarding.php");
        let php = std::fs::read_to_string(path).expect("onboarding.php");
        let keys: Vec<&str> = php
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with('\'') && l.contains("=> true,"))
            .filter_map(|l| l[1..].split('\'').next())
            .collect();
        assert_eq!(keys, super::ONBOARDING);
    }
}
