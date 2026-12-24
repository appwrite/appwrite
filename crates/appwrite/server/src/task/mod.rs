//! The operator commands of this binary (`Appwrite\Platform\Services\Tasks`).

use appwrite_core::task::Task;

mod vars;
mod version;

/// Every command, by name.
pub static TASKS: &[&dyn Task] = &[&vars::Vars, &version::Version];
