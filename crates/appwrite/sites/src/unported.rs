//! What the Sites routes refuse as not implemented ([`appwrite_core::unported`]): each a request
//! PHP serves through a part of the module this port does not have yet.

use appwrite_core::unported::Reason;

/// Why a Sites request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// A site connected to a repository, or moved to another installation of its provider.
    RepositoryConnection,
    /// A site switched to a runtime that builds in another image: the cache of the old one has to be
    /// deleted from the builds' storage.
    BuildCache,
    /// The end of a deployment whose commit or pull request shows its state: the provider has to be
    /// told of it.
    RepositoryReport,
    /// A deployed site needs its runtime restarted by the executor.
    RuntimeRestart,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 4] =
    [Unported::RepositoryConnection, Unported::BuildCache, Unported::RepositoryReport, Unported::RuntimeRestart];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::RepositoryConnection => "repositoryConnection",
            Unported::BuildCache => "buildCache",
            Unported::RepositoryReport => "repositoryReport",
            Unported::RuntimeRestart => "runtimeRestart",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::RepositoryConnection => "Connecting a site to a repository is not served here yet.",
            Unported::BuildCache => "Switching a site's build runtime is not served here yet.",
            Unported::RepositoryReport => "Reporting a deployment to its repository is not served here yet.",
            Unported::RuntimeRestart => "Restarting a site runtime is not served here.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_a_fixed_set_of_names() {
        let names: Vec<&str> = ALL.into_iter().map(Reason::name).collect();
        assert_eq!(names, ["repositoryConnection", "buildCache", "repositoryReport", "runtimeRestart"]);
    }
}
