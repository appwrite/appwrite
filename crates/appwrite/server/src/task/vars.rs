//! `Appwrite\Platform\Tasks\Vars`.

use appwrite_core::task::{Error, Task};
use async_trait::async_trait;
use serde_json::Value;

/// The documented variables, by category, below the assets root.
const VARIABLES: &str = "app/config/variables.json";

pub struct Vars;

#[async_trait]
impl Task for Vars {
    fn name(&self) -> &'static str {
        "vars"
    }

    fn description(&self) -> &'static str {
        "List all the server environment variables"
    }

    async fn run(&self, _arguments: &[String]) -> Result<(), Error> {
        for name in names()? {
            println!("- {name}={}", std::env::var(&name).unwrap_or_default());
        }
        Ok(())
    }
}

/// The documented variables' names, in the order of the file.
fn names() -> Result<Vec<String>, Error> {
    let path = appwrite_core::config::assets_root().join(VARIABLES);
    let contents = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let categories: Vec<Value> =
        serde_json::from_str(&contents).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(categories
        .iter()
        .flat_map(|category| category["variables"].as_array().into_iter().flatten())
        .filter_map(|variable| variable["name"].as_str().map(str::to_owned))
        .collect())
}
