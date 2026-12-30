//! The comment on a pull request that lists its deployments (`Appwrite\Vcs\Comment`). Its first line
//! carries the builds it lists, which the next change reads back.
use appwrite_core::config::Config;
use php_std::encoding::{base64_decode, base64_encode, urlencode};
use php_std::json::{self, Flags};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const STATE_PREFIX: &str = "[appwrite]: #";

/// The latest build of a resource. A comment written before an attribute was added has it empty.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Build {
    pub project_name: String,
    pub project_id: String,
    pub region: String,
    pub resource_name: String,
    pub resource_id: String,
    pub resource_type: String,
    pub build_status: String,
    pub deployment_id: String,
    pub action: Value,
    pub preview_url: String,
    pub commit_hash: String,
}

/// The builds a comment lists, by project and resource, in the order they were first added.
#[derive(Debug, Default)]
pub struct Comment {
    builds: Map<String, Value>,
}

impl Comment {
    pub fn parse(comment: &str) -> Self {
        let state = comment.split('\n').next().unwrap_or_default().get(STATE_PREFIX.len()..).unwrap_or_default();
        let state = base64_decode(state.as_bytes(), false).unwrap_or_default();
        let builds = match serde_json::from_slice(&state) {
            Ok(Value::Object(mut state)) => match state.remove("builds") {
                Some(Value::Object(builds)) => builds,
                Some(_) => Map::new(),
                // Once the state was the builds alone.
                None => state,
            },
            _ => Map::new(),
        };
        Self { builds }
    }

    pub fn add(&mut self, build: &Build) {
        self.builds.insert(format!("{}_{}", build.project_id, build.resource_id), serde_json::json!(build));
    }

    pub fn render(&self, config: &Config, with_images: bool) -> Result<String, String> {
        let state = <php_std::Value>::from_json(&serde_json::json!({"builds": self.builds}));
        let state = json::encode(&state, Flags::NONE, json::DEFAULT_DEPTH).map_err(|error| format!("{error:?}"))?;
        let builds: Vec<Build> =
            self.builds.values().filter_map(|build| serde_json::from_value(build.clone()).ok()).collect();
        let page = Page { config, with_images };

        let mut projects: Vec<&Build> = Vec::new();
        for build in &builds {
            if projects.iter().all(|project| project.project_id != build.project_id) {
                projects.push(build);
            }
        }
        let mut text = format!("{STATE_PREFIX}{}\n\n## Deployments\n\n", base64_encode(state.as_bytes()));
        for (index, project) in projects.iter().enumerate() {
            text.push_str(&format!("Project **{}** · `{}`\n\n", project.project_name, project.project_id));
            for (kind, title) in [("site", "Sites"), ("function", "Functions")] {
                let listed: Vec<&Build> = builds
                    .iter()
                    .filter(|build| build.project_id == project.project_id && build.resource_type == kind)
                    .collect();
                if !listed.is_empty() {
                    text.push_str(&page.table(kind == "site", title, index == 0, &listed));
                }
            }
        }
        if projects.len() > 1 {
            text.push_str("---\n\n");
        }
        text.push_str(&format!("\n<br>\n\n> [!TIP]\n> {}\n\n", page.tip(&builds)));
        Ok(text)
    }
}

/// What a comment links to, and whether its provider shows images.
struct Page<'a> {
    config: &'a Config,
    with_images: bool,
}

impl Page<'_> {
    fn table(&self, is_site: bool, title: &str, is_open: bool, builds: &[&Build]) -> String {
        let columns: &[&str] = if is_site {
            &["Site", "Commit", "Status", "Preview", "QR", "Details"]
        } else {
            &["Function", "Commit", "Status", "Details"]
        };
        let row = |cells: &[&str]| format!("| {} |\n", cells.join(" | "));
        let mut text = format!(
            "<details{}>\n<summary>{title} ({})</summary>\n\n<br>\n\n",
            if is_open { " open" } else { "" },
            builds.len()
        );
        text.push_str(&row(columns));
        text.push_str(&row(&vec![":-"; columns.len()]));
        for build in builds {
            let commit = build.commit_hash.get(..7).unwrap_or(&build.commit_hash);
            let commit = if commit.is_empty() { String::new() } else { format!("`{commit}`") };
            let mut cells = vec![format!("**{}**", build.resource_name), commit, self.status(&build.build_status)];
            if is_site {
                let address = urlencode(build.preview_url.as_bytes());
                let code = self.image("/images/vcs/qr-light.svg", "/images/vcs/qr-dark.svg", "QR Code", 28);
                let code = if self.with_images { code } else { "QR Code".to_owned() };
                cells.push(format!("[Preview URL]({})", build.preview_url));
                cells.push(format!("[{code}]({}/v1/avatars/qr?text={address})", self.origin()));
            }
            cells.push(self.details(is_site, build));
            text.push_str(&row(&cells.iter().map(String::as_str).collect::<Vec<_>>()));
        }
        text.push_str("\n</details>\n\n");
        text
    }

    fn details(&self, is_site: bool, build: &Build) -> String {
        if build.action["type"] != "logs" {
            return format!("[Authorize]({})", build.action["url"].as_str().unwrap_or_default());
        }
        if build.deployment_id.is_empty() {
            return String::new();
        }
        format!("[View logs]({}/deployments/{})", self.resource(is_site, build), build.deployment_id)
    }

    /// The state's image, then its label. A state without an image shows its label alone.
    fn status(&self, status: &str) -> String {
        let (label, image) = match status {
            "waiting" => ("Queued", "waiting"),
            "processing" => ("Processing", "building"),
            "building" => ("Building", "building"),
            "ready" => ("Ready", "ready"),
            "failed" => ("Failed", "failed"),
            "canceled" => return "_Canceled_".to_owned(),
            _ => return String::new(),
        };
        let extension = if image == "building" { "gif" } else { "png" };
        let path = |theme: &str| format!("/images/vcs/status-{image}-{theme}.{extension}");
        format!("{} _{label}_", self.image(&path("light"), &path("dark"), label, 85))
    }

    /// What a push does, and where the comment is switched off.
    fn tip(&self, builds: &[Build]) -> String {
        let settings = match builds {
            [build] => {
                let resource = self.resource(build.resource_type == "site", build);
                format!("in [Git automation]({resource}/settings/git)")
            }
            _ => "under **Git automation** in the settings of each site or function".to_owned(),
        };
        format!("Push a commit to redeploy, or switch these comments off {settings}.")
    }

    /// The resource in the console.
    fn resource(&self, is_site: bool, build: &Build) -> String {
        let console = self.config.platform["consoleUrl"].as_str().unwrap_or_default();
        let collection = if is_site { "sites" } else { "functions" };
        format!("{console}/projects/{}/{collection}/{}", build.project_id, build.resource_id)
    }

    fn origin(&self) -> String {
        let hostname = self.config.platform["consoleHostname"].as_str().unwrap_or_default();
        format!("{}://{hostname}", self.config.link_scheme)
    }

    fn image(&self, light: &str, dark: &str, alt: &str, width: u32) -> String {
        if !self.with_images {
            return String::new();
        }
        let origin = self.origin();
        format!(
            "<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"{origin}{dark}\"><img alt=\"{alt}\" width=\"{width}\" align=\"absmiddle\" src=\"{origin}{light}\"></picture>"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(project: (&str, &str), resource: (&str, &str, &str), status: &str, id: &str, preview: &str) -> Build {
        Build {
            project_id: project.0.to_owned(),
            project_name: project.1.to_owned(),
            region: "fra".to_owned(),
            resource_id: resource.0.to_owned(),
            resource_name: resource.1.to_owned(),
            resource_type: resource.2.to_owned(),
            build_status: status.to_owned(),
            deployment_id: id.to_owned(),
            action: serde_json::json!({"type": "logs"}),
            preview_url: preview.to_owned(),
            commit_hash: "abc1234567".to_owned(),
        }
    }

    /// `tests/fixtures` holds what `Appwrite\Vcs\Comment` writes for the same builds.
    #[test]
    fn a_comment_is_written_as_php_writes_it() {
        let mut config = Config::from_env();
        config.link_scheme = "http";
        config.platform = serde_json::json!({"consoleUrl": "http://localhost", "consoleHostname": "localhost"});
        let (one, two) = (("p1", "Café / One"), ("p2", "Two"));
        let (blog, shop) = (("s1", "Blog", "site"), ("s2", "Shop", "site"));

        let mut comment = Comment::default();
        comment.add(&build(one, blog, "building", "d1", "https://d1.sites.test/?a=b c"));
        let hello = build(one, ("f1", "Hello", "function"), "ready", "d2", "");
        comment.add(&Build { commit_hash: String::new(), ..hello });
        comment.add(&Build {
            action: serde_json::json!({"type": "authorize", "url": "http://localhost/authorize"}),
            commit_hash: "def".to_owned(),
            ..build(two, shop, "waiting", "", "")
        });
        // Read back between two changes, as every change of a comment is.
        let mut comment = Comment::parse(&comment.render(&config, true).unwrap());
        comment.add(&build(one, shop, "failed", "", "https://x.test"));
        comment.add(&build(one, blog, "canceled", "d3", "https://d3.sites.test"));
        assert_eq!(comment.render(&config, true).unwrap(), include_str!("../tests/fixtures/comment.md"));
        assert_eq!(comment.render(&config, false).unwrap(), include_str!("../tests/fixtures/comment-text.md"));
    }

    #[test]
    fn a_comment_without_a_state_starts_empty() {
        for comment in ["", "Looks good", "é", "[appwrite]: #!!"] {
            assert!(Comment::parse(comment).builds.is_empty(), "{comment}");
        }
        // The state before it named its builds.
        let state = base64_encode(br#"{"p_s": {"projectId": "p"}}"#);
        assert_eq!(Comment::parse(&format!("{STATE_PREFIX}{state}\n\nText")).builds.len(), 1);
    }
}
