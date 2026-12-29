//! What the Sites routes refuse as not implemented ([`appwrite_core::unported`]): each a request
//! PHP serves through a part of the module this port does not have yet.

use appwrite_core::unported::Reason;

/// Why a Sites request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// An update that connects a site to a repository: the site is then built from it.
    RepositoryConnection,
    /// A Git provider this process has no credentials for, which PHP may have.
    ProviderCredentials,
    /// Switching build images needs access to the build cache.
    BuildCache,
    /// A deployed site needs its runtime restarted by the executor.
    RuntimeRestart,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 4] =
    [Unported::RepositoryConnection, Unported::ProviderCredentials, Unported::BuildCache, Unported::RuntimeRestart];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::RepositoryConnection => "repositoryConnection",
            Unported::ProviderCredentials => "providerCredentials",
            Unported::BuildCache => "buildCache",
            Unported::RuntimeRestart => "runtimeRestart",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::RepositoryConnection => "Connecting a site to a repository is not served here yet.",
            Unported::ProviderCredentials => "The site's Git provider is not configured here.",
            Unported::BuildCache => "Switching a site's build runtime is not served here yet.",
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
        assert_eq!(names, ["repositoryConnection", "providerCredentials", "buildCache", "runtimeRestart"]);
    }
}
