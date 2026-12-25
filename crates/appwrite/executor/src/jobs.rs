//! Client of the OpenRuntimes jobs service, which runs builds
//! (`OpenRuntimes\Orchestrator\Jobs`).

use std::time::Duration;

use utopia_client::Client;

use crate::runtime_id;

/// `Deployments::id($projectId, $deploymentId)`: the job that builds a deployment.
pub fn build_id(project_id: &str, deployment_id: &str) -> String {
    format!("{}-build", runtime_id(project_id, deployment_id))
}

/// The jobs service at `_APP_JOBS_HOST`.
#[derive(Clone)]
pub struct Jobs {
    host: String,
    secret: String,
    client: Client,
}

impl Jobs {
    pub fn new(host: impl Into<String>, secret: impl Into<String>) -> Self {
        let client = Client::new().with_timeout(Duration::from_secs(30));
        Self { host: host.into().trim_end_matches('/').to_owned(), secret: secret.into(), client }
    }

    /// Stops the job `id` (`Jobs::delete()`). One the service does not know is an error, as any
    /// other refusal is.
    pub async fn delete(&self, id: &str) -> Result<(), String> {
        if self.host.is_empty() {
            return Err("_APP_JOBS_HOST is not configured".to_owned());
        }
        // Project and deployment IDs hold no character a path would have to escape.
        let request = self
            .client
            .delete(format!("{}/v1/jobs/{id}", self.host))
            .header("authorization", format!("Bearer {}", self.secret))
            .build()
            .map_err(|error| error.to_string())?;
        let response = self.client.send(request).await.map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        if status < 400 { Ok(()) } else { Err(format!("The jobs service returned HTTP {status}")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DeploymentsTest`: an ID with a hyphen names the project's length, so no pair is ambiguous.
    #[test]
    fn a_build_is_named_as_its_runtime() {
        assert_eq!(build_id("p1", "d1"), "p1-d1-build");
        assert_eq!(build_id("my-project", "d1"), "my-project-d1-10-build");
    }
}
