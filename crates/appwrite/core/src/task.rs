//! Operator commands (`Utopia\Platform\Action` of type task, `Appwrite\Platform\Services\Tasks`).
//!
//! A command is one [`Task`]. A binary lists the tasks it runs, so an edition adds its own
//! by listing them beside CE's, without changing CE.

use async_trait::async_trait;

/// What stops a task: printed to the operator, and the process exits with 1.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// One operator command.
#[async_trait]
pub trait Task: Sync {
    /// The name an operator types (`getName()`).
    fn name(&self) -> &'static str;

    /// One line on what the command does (`desc()`).
    fn description(&self) -> &'static str;

    /// Runs the command with the arguments typed after its name.
    async fn run(&self, arguments: &[String]) -> Result<(), Error>;
}

/// The task of `tasks` an operator names.
pub fn find<'a>(tasks: &[&'a dyn Task], name: &str) -> Option<&'a dyn Task> {
    tasks.iter().copied().find(|task| task.name() == name)
}
