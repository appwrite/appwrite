//! `Appwrite\Platform\Tasks\Version`.

use appwrite_core::config::Config;
use appwrite_core::task::{Error, Task};
use async_trait::async_trait;

pub struct Version;

#[async_trait]
impl Task for Version {
    fn name(&self) -> &'static str {
        "version"
    }

    fn description(&self) -> &'static str {
        "Get the server version"
    }

    /// PHP prints `UNKNOWN` without `_APP_VERSION`; this prints the build's version.
    async fn run(&self, _arguments: &[String]) -> Result<(), Error> {
        println!("{}", Config::from_env().version);
        Ok(())
    }
}
