//! Request services for the Errors module.

use super::ActionContext;
use crate::{Error, Result};

impl ActionContext<'_> {
    /// The ClickHouse error events and their hourly rollup are read from (`errorStore`).
    pub fn errors_clickhouse(&self) -> Result<&utopia_clickhouse::Client> {
        self.0.state.errors.as_ref().ok_or_else(|| Error::internal("Errors ClickHouse connection is not configured"))
    }
}
