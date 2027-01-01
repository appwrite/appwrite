//! Queue messages written by the PHP `Jobs` publisher.

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub struct Message {
    #[serde(default)]
    pub project: Project,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub event: String,
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub data: Value,
}

#[derive(Default, Deserialize)]
pub struct Project {
    #[serde(default, rename = "$id")]
    pub id: String,
    #[serde(default, rename = "$sequence")]
    pub sequence: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Metadata {
    pub deployment_id: String,
    pub secrets: Value,
}

#[derive(Deserialize)]
pub struct Log {
    #[serde(rename = "jobId")]
    _job_id: String,
    #[serde(rename = "stream")]
    _stream: String,
    pub lines: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    #[serde(rename = "jobId")]
    _job_id: String,
    pub artifact_id: String,
    pub artifact_type: String,
    pub status: String,
    #[serde(default)]
    pub content: Value,
    pub error: Option<CallbackError>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exit {
    #[serde(rename = "jobId")]
    _job_id: String,
    #[serde(rename = "image")]
    _image: String,
    #[serde(rename = "reason")]
    _reason: Option<String>,
    pub exit_code: i64,
    pub duration_seconds: Option<f64>,
    pub error: Option<CallbackError>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct CallbackError {
    pub code: String,
    pub message: String,
}

pub enum Callback {
    Log(Log),
    Artifact(Artifact),
    Exit(Exit),
    Complete,
    Other,
}

impl Message {
    pub fn metadata(&self) -> Result<Metadata, serde_json::Error> {
        self.data
            .get("meta")
            .filter(|meta| !meta.is_null())
            .map_or_else(|| Ok(Metadata::default()), |meta| Metadata::deserialize(meta))
    }

    pub fn callback(&self) -> Result<Callback, serde_json::Error> {
        let data = &self.data;
        Ok(match self.event.as_str() {
            "orchestrator.job.log" => Callback::Log(Log::deserialize(data)?),
            "orchestrator.job.artifact" => Callback::Artifact(Artifact::deserialize(data)?),
            "orchestrator.job.exit" => Callback::Exit(Exit::deserialize(data)?),
            "orchestrator.job.complete" => Callback::Complete,
            _ => Callback::Other,
        })
    }
}

impl Artifact {
    pub fn user_message(&self, repository_source: bool) -> Option<&'static str> {
        let error = self.error.as_ref()?;
        match error.code.as_str() {
            "archive_empty" => Some("The source archive is empty."),
            "archive_unknown_format" => Some("The source archive format is not recognized."),
            "archive_corrupt" => Some("The source archive is corrupt or incomplete. Re-create it and try again."),
            "archive_path_invalid" => {
                Some("The source archive contains a path or link that points outside the archive.")
            }
            "archive_layout_mismatch" => Some("No files found in the source archive at the configured root directory."),
            "clone_failed" => {
                Some("Failed to clone the repository. Check that the repository and branch exist and are accessible.")
            }
            "download_http_error" if repository_source => match error.message.as_str() {
                "Download failed with status 401" | "Download failed with status 403" => Some(
                    "Access to the repository was denied. Check that it is still accessible to your Git installation.",
                ),
                "Download failed with status 404" => Some("The repository, branch or commit could not be found."),
                _ => None,
            },
            _ => None,
        }
    }
}

impl Exit {
    pub fn failure_message(&self) -> Option<String> {
        let error = self.error.as_ref()?;
        Some(if error.code == "job_exit_nonzero" {
            format!("Build failed with exit code {}.", self.exit_code)
        } else {
            error.message.clone()
        })
    }
}
