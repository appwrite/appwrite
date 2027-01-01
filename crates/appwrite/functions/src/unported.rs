//! What the Functions routes refuse as not implemented ([`appwrite_core::unported`]): each a
//! request PHP serves through a part of the module this port does not have yet.

use appwrite_core::unported::Reason;

/// Why a Functions request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// A function for a response format before 1.4.0, whose `V16` filter computes the
    /// schedule's previous and next runs from its CRON expression.
    ScheduleRuns,
    /// A sync, scheduled or ambiguous execution.
    ExecutionForm,
    /// A legacy deployment, a build to cancel or a provider to notify.
    DeploymentCleanup,
    /// Deployment storage or Jobs unavailable.
    DeploymentAccess,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 4] =
    [Unported::ScheduleRuns, Unported::ExecutionForm, Unported::DeploymentCleanup, Unported::DeploymentAccess];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::ScheduleRuns => "scheduleRuns",
            Unported::ExecutionForm => "executionForm",
            Unported::DeploymentCleanup => "deploymentCleanup",
            Unported::DeploymentAccess => "deploymentAccess",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::ExecutionForm => "Only JSON creates, synchronous or immediate, are served here.",
            Unported::DeploymentCleanup => "PHP handles legacy deployments, build cancellation and provider reports.",
            Unported::DeploymentAccess => "PHP handles uploads without build storage or Jobs access.",
            Unported::ScheduleRuns => "Functions in a response format before 1.4.0 are not served here yet.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_a_fixed_set_of_names() {
        let names: Vec<&str> = ALL.into_iter().map(Reason::name).collect();
        assert_eq!(names, ["scheduleRuns", "executionForm", "deploymentCleanup", "deploymentAccess"]);
    }
}
