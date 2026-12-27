//! The scratch directory of one job, `{root}/jobs/{YmdHi}~{project}~{video}~{type}-{job}` with `in`
//! and `out` under it. Maintenance finds abandoned ones by that name, and deleting a project or a
//! video by the IDs in it.

use std::path::{Path, PathBuf};

use utopia_async::fs;

use crate::failure::Result;

/// `APP_STORAGE_VIDEOS_TMP`.
pub const SCRATCH: &str = "/storage/videos-tmp";

#[derive(Debug)]
pub struct Workspace {
    base: PathBuf,
}

impl Workspace {
    /// Call it only once the job has claimed its row: a rendition's directory carries its ID, and
    /// another run of the same message may be writing there.
    pub async fn create(scratch: &Path, project: &str, video: &str, kind: &str, job: &str) -> Result<Self> {
        let stamp = php_std::datetime::gmdate(b"YmdHi", php_std::datetime::time());
        let name = format!("{}~{project}~{video}~{kind}-{job}", String::from_utf8_lossy(&stamp));
        let workspace = Self { base: scratch.join("jobs").join(name) };
        fs::create_dir_all(workspace.input()).await?;
        fs::create_dir_all(workspace.output()).await?;
        Ok(workspace)
    }

    pub fn path(&self) -> &Path {
        &self.base
    }

    /// Where a source that cannot be read in place is copied to.
    pub fn input(&self) -> PathBuf {
        self.base.join("in")
    }

    /// Where ffmpeg writes.
    pub fn output(&self) -> PathBuf {
        self.base.join("out")
    }

    /// Removes the directory; `false` when something of it is left. A sweep removing it at the same
    /// time fails the walk but leaves nothing behind, which is all that matters.
    pub async fn remove(&self) -> bool {
        fs::remove_dir_all(&self.base).await.is_ok() || !fs::try_exists(&self.base).await.unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[utopia_async::test]
    async fn a_job_has_a_directory_named_after_everything_it_belongs_to() {
        let scratch = tempfile::tempdir().unwrap();
        let workspace = Workspace::create(scratch.path(), "p1", "v1", "rendition", "r1").await.unwrap();

        let name = workspace.path().file_name().unwrap().to_str().unwrap();
        let (stamp, rest) = name.split_once('~').unwrap();
        assert_eq!((stamp.len(), rest), (12, "p1~v1~rendition-r1"));
        assert!(stamp.bytes().all(|byte| byte.is_ascii_digit()));
        assert!(workspace.path().starts_with(scratch.path().join("jobs")));
        assert!(workspace.input().is_dir() && workspace.output().is_dir());

        std::fs::write(workspace.output().join("a.ts"), "a").unwrap();
        assert!(workspace.remove().await);
        assert!(!workspace.path().exists());
        assert!(workspace.remove().await, "nothing left to remove");
    }
}
