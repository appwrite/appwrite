//! PR comment state parser & markdown renderer (`Appwrite\Vcs\Comment`).

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::payload::{PlatformPayload, ProjectPayload, ResourcePayload};

const STATE_PREFIX: &str = "[appwrite]: #";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentBuild {
    #[serde(default)]
    pub project_name: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default = "default_region")]
    pub region: String,
    #[serde(default)]
    pub resource_name: String,
    #[serde(default)]
    pub resource_id: String,
    #[serde(default)]
    pub resource_type: String,
    #[serde(default)]
    pub build_status: String,
    #[serde(default)]
    pub deployment_id: String,
    #[serde(default)]
    pub action: Value,
    #[serde(default)]
    pub preview_url: String,
    #[serde(default)]
    pub commit_hash: String,
}

fn default_region() -> String {
    "default".to_owned()
}

pub struct Comment {
    platform: PlatformPayload,
    protocol: &'static str,
    with_images: bool,
    builds: Map<String, Value>,
}

impl Comment {
    pub fn new(platform: PlatformPayload, protocol: &'static str, with_images: bool) -> Self {
        Self { platform, protocol, with_images, builds: Map::new() }
    }

    pub fn parse(&mut self, comment: &str) {
        let first_line = comment.split('\n').next().unwrap_or("");
        let Some(encoded) = first_line.strip_prefix(STATE_PREFIX) else {
            return;
        };
        let Ok(raw) = STANDARD.decode(encoded.trim()) else {
            return;
        };
        let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(&raw) else {
            return;
        };
        if let Some(Value::Object(builds)) = map.get("builds") {
            self.builds = builds.clone();
        } else {
            self.builds = map;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_build(
        &mut self,
        project: &ProjectPayload,
        resource: &ResourcePayload,
        resource_type: &str,
        status: &str,
        deployment_id: &str,
        preview_url: &str,
        commit_hash: &str,
    ) {
        let id = format!("{}_{}", project.id, resource.id);
        let region = if project.region.is_empty() { "default" } else { &project.region };
        self.builds.insert(
            id,
            json!({
                "projectName": project.name,
                "projectId": project.id,
                "region": region,
                "resourceName": resource.name,
                "resourceId": resource.id,
                "resourceType": resource_type,
                "buildStatus": status,
                "deploymentId": deployment_id,
                "action": { "type": "logs" },
                "previewUrl": preview_url,
                "commitHash": commit_hash,
            }),
        );
    }

    pub fn generate(&self) -> String {
        let state_json = serde_json::to_string(&json!({ "builds": self.builds })).unwrap_or_default();
        let mut text = format!("{STATE_PREFIX}{}\n\n## Deployments\n\n", STANDARD.encode(state_json));

        // Preserve insertion order of projects and resources (serde_json has preserve_order).
        let mut projects: Vec<(String, String, Vec<CommentBuild>, Vec<CommentBuild>)> = Vec::new();
        for val in self.builds.values() {
            let Ok(build) = serde_json::from_value::<CommentBuild>(val.clone()) else { continue };
            let entry = match projects.iter_mut().find(|(id, _, _, _)| id == &build.project_id) {
                Some(e) => e,
                None => {
                    projects.push((build.project_id.clone(), build.project_name.clone(), Vec::new(), Vec::new()));
                    projects.last_mut().expect("pushed")
                }
            };
            match build.resource_type.as_str() {
                "site" => {
                    entry.2.retain(|b| b.resource_id != build.resource_id);
                    entry.2.push(build);
                }
                "function" => {
                    entry.3.retain(|b| b.resource_id != build.resource_id);
                    entry.3.push(build);
                }
                _ => {}
            }
        }

        let total_projects = projects.len();
        for (i, (project_id, project_name, sites, functions)) in projects.into_iter().enumerate() {
            text.push_str(&format!("Project **{project_name}** · `{project_id}`\n\n"));
            let is_open = i == 0;

            for (is_site, title, list) in [(true, "Sites", sites), (false, "Functions", functions)] {
                if list.is_empty() {
                    continue;
                }
                let collection = if is_site { "sites" } else { "functions" };
                let cols: &[&str] = if is_site {
                    &["Site", "Commit", "Status", "Preview", "QR", "Details"]
                } else {
                    &["Function", "Commit", "Status", "Details"]
                };

                text.push_str(if is_open { "<details open>\n" } else { "<details>\n" });
                text.push_str(&format!("<summary>{title} ({})</summary>\n\n<br>\n\n", list.len()));
                text.push_str(&format!("| {} |\n", cols.join(" | ")));
                text.push_str(&format!("| {} |\n", vec![":-"; cols.len()].join(" | ")));

                for r in list {
                    let short_commit = if r.commit_hash.is_empty() {
                        String::new()
                    } else {
                        let prefix: String = r.commit_hash.chars().take(7).collect();
                        format!("`{prefix}`")
                    };
                    let mut cells =
                        vec![format!("**{}**", r.resource_name), short_commit, self.render_status(&r.build_status)];
                    if is_site {
                        let qr_url = format!(
                            "{}://{}/v1/avatars/qr?text={}",
                            self.protocol,
                            self.platform.console_hostname,
                            urlencode(&r.preview_url),
                        );
                        cells.push(format!("[Preview URL]({})", r.preview_url));
                        let qr_cell = if self.with_images {
                            format!(
                                "[{}]({qr_url})",
                                self.render_image("/images/vcs/qr-light.svg", "/images/vcs/qr-dark.svg", "QR Code", 28)
                            )
                        } else {
                            format!("[QR Code]({qr_url})")
                        };
                        cells.push(qr_cell);
                    }
                    let action_type = r.action.get("type").and_then(Value::as_str).unwrap_or("");
                    if action_type == "logs" {
                        if r.deployment_id.is_empty() {
                            cells.push(String::new());
                        } else {
                            let logs_url = format!(
                                "{}/projects/{project_id}/{collection}/{}/deployments/{}",
                                self.platform.console_url, r.resource_id, r.deployment_id
                            );
                            cells.push(format!("[View logs]({logs_url})"));
                        }
                    } else {
                        let url = r.action.get("url").and_then(Value::as_str).unwrap_or("");
                        cells.push(format!("[Authorize]({url})"));
                    }
                    text.push_str(&format!("| {} |\n", cells.join(" | ")));
                }
                text.push_str("\n</details>\n\n");
            }

            if total_projects > 1 && i == total_projects - 1 {
                text.push_str("---\n\n");
            }
        }

        text.push_str(&format!("\n<br>\n\n> [!TIP]\n> {}\n\n", self.render_tip()));
        text
    }

    fn render_status(&self, status: &str) -> String {
        let label = match status {
            "waiting" => "Queued",
            "processing" => "Processing",
            "building" => "Building",
            "ready" => "Ready",
            "failed" => "Failed",
            "canceled" => "Canceled",
            _ => return String::new(),
        };
        if status == "canceled" {
            return format!("_{label}_");
        }
        let img = if status == "processing" || status == "building" { "building" } else { status };
        let ext = if img == "building" { "gif" } else { "png" };
        let light = format!("/images/vcs/status-{img}-light.{ext}");
        let dark = format!("/images/vcs/status-{img}-dark.{ext}");
        format!("{} _{label}_", self.render_image(&light, &dark, label, 85))
    }

    fn render_tip(&self) -> String {
        let settings = if self.builds.len() == 1 {
            if let Some(val) = self.builds.values().next()
                && let Ok(build) = serde_json::from_value::<CommentBuild>(val.clone())
            {
                let collection = if build.resource_type == "site" { "sites" } else { "functions" };
                format!(
                    "in [Git automation]({}/projects/{}/{collection}/{}/settings/git)",
                    self.platform.console_url, build.project_id, build.resource_id
                )
            } else {
                "under **Git automation** in the settings of each site or function".to_owned()
            }
        } else {
            "under **Git automation** in the settings of each site or function".to_owned()
        };
        format!("Push a commit to redeploy, or switch these comments off {settings}.")
    }

    fn render_image(&self, light: &str, dark: &str, alt: &str, width: u32) -> String {
        if !self.with_images {
            return String::new();
        }
        let light_url = format!("{}://{}{light}", self.protocol, self.platform.console_hostname);
        let dark_url = format!("{}://{}{dark}", self.protocol, self.platform.console_hostname);
        format!(
            "<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"{dark_url}\"><img alt=\"{alt}\" width=\"{width}\" align=\"absmiddle\" src=\"{light_url}\"></picture>"
        )
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(byte as char),
            b' ' => out.push('+'),
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_round_trips_and_renders_table() {
        let platform = PlatformPayload {
            console_hostname: "cloud.appwrite.io".into(),
            console_url: "https://cloud.appwrite.io/console".into(),
            ..Default::default()
        };
        let project =
            ProjectPayload { id: "proj-1".into(), name: "Acme".into(), region: "fra".into(), ..Default::default() };
        let resource = ResourcePayload {
            id: "fn-1".into(),
            collection: "functions".into(),
            name: "Hello".into(),
            ..Default::default()
        };

        let mut c = Comment::new(platform.clone(), "https", true);
        c.add_build(&project, &resource, "function", "failed", "dep-1", "", "abcdef123456");
        let md = c.generate();
        assert!(md.starts_with("[appwrite]: #"));
        assert!(md.contains("Project **Acme** · `proj-1`"));
        assert!(md.contains("| **Hello** | `abcdef1` |"));
        assert!(md.contains("_Failed_"));

        let mut c2 = Comment::new(platform, "https", false);
        c2.parse(&md);
        let md2 = c2.generate();
        assert!(md2.contains("**Hello**"));
        assert!(!md2.contains("<picture>"));
    }
}
