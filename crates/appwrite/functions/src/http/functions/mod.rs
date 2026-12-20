//! `Modules/Functions/Http/Functions`.

pub mod delete;
pub mod deployment;
pub mod get;
pub mod list;

use appwrite_core::Result;
use appwrite_core::platform::Context;

use crate::unported::Unported;

/// Functions for a format before 1.4.0 are `V16`'s, which this port does not have
/// ([`Unported::ScheduleRuns`]).
pub(crate) fn refuse_old_formats(context: &mut Context) -> Result<()> {
    if context.render().before(1, 4, 0) {
        return Err(appwrite_core::unported::refuse(context, Unported::ScheduleRuns));
    }
    Ok(())
}
