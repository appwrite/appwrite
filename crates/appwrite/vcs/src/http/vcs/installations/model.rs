use appwrite_core::database::documents::Attributes;
use serde::Serialize;
use utopia_database::Document;
use utopia_system::{env, env_or};

#[derive(Serialize)]
pub(super) struct InstallationList {
    pub total: i64,
    pub installations: Vec<Installation>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Installation {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    provider: String,
    organization: String,
    provider_installation_id: String,
    organization_url: String,
    personal: bool,
    review_new_repositories: bool,
}

impl From<&Document> for Installation {
    fn from(row: &Document) -> Self {
        let provider = row.string_or_empty("provider");
        let organization = row.string_or_empty("organization");
        Self {
            id: row.id().to_owned(),
            created_at: date(row, "$createdAt"),
            updated_at: date(row, "$updatedAt"),
            organization_url: organization_url(&provider, &organization).unwrap_or_default(),
            provider,
            organization,
            provider_installation_id: row.string_or_empty("providerInstallationId"),
            personal: row.boolean("personal").unwrap_or_default(),
            review_new_repositories: row.boolean("reviewNewRepositories").unwrap_or_default(),
        }
    }
}

fn date(row: &Document, key: &str) -> String {
    let value = row.string_or_empty(key);
    if value.as_bytes().get(10) == Some(&b' ') {
        return utopia_database::datetime::format_tz(Some(&value)).unwrap_or(value);
    }
    value
}

// VcsFactory::isConfigured checks every required setting before adding a browser URL.
fn organization_url(provider: &str, owner: &str) -> Option<String> {
    let required: &[&str] = match provider {
        "github" => &["APP_NAME", "PRIVATE_KEY", "APP_ID", "CLIENT_ID", "CLIENT_SECRET", "WEBHOOK_SECRET"],
        "gitea" => &["ENDPOINT", "CLIENT_ID", "CLIENT_SECRET", "WEBHOOK_SECRET"],
        "gitlab" | "bitbucket" => &["CLIENT_ID", "CLIENT_SECRET", "WEBHOOK_SECRET"],
        "origin" => &["CLIENT_ID", "PRIVATE_KEY"],
        "entire" => &["PLUGIN", "PRIVATE_KEY", "ISSUER"],
        _ => return None,
    };
    let prefix = provider.to_ascii_uppercase();
    for field in required {
        env(&format!("_APP_VCS_{prefix}_{field}"))?;
    }
    let endpoint = match provider {
        "github" => "https://github.com".into(),
        "bitbucket" => "https://bitbucket.org".into(),
        "origin" => "https://cursor.com/codebase".into(),
        "entire" if owner.starts_with("gh/") => "https://entire.com".into(),
        "entire" => "https://entire.com/et".into(),
        "gitlab" => env_or("_APP_VCS_GITLAB_ENDPOINT", "https://gitlab.com").into_owned(),
        "gitea" => env("_APP_VCS_GITEA_BROWSER_ENDPOINT").or_else(|| env("_APP_VCS_GITEA_ENDPOINT"))?,
        _ => return None,
    };
    Some(format!("{}/{owner}", endpoint.trim_end_matches('/')))
}
