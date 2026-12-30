//! What the Account routes refuse as not implemented ([`appwrite_core::unported`]): each a
//! request PHP serves through a part of the module this port does not have yet.

use appwrite_core::unported::Reason;

/// Why an Account request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// An OAuth2 provider whose class has no port here ([`crate::oauth2::PORTED`] lists the ones
    /// that do): a sign-in with it, or the refresh of a session it issued.
    OAuth2Provider,
    /// The Console app ID is configured here but only PHP may have the corresponding secret.
    OAuth2ConsoleConfig,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 2] = [Unported::OAuth2Provider, Unported::OAuth2ConsoleConfig];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::OAuth2Provider => "oauth2Provider",
            Unported::OAuth2ConsoleConfig => "oauth2ConsoleConfig",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::OAuth2Provider => "This OAuth2 provider is not served here yet.",
            Unported::OAuth2ConsoleConfig => "The Console OAuth2 provider configuration is incomplete.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_a_fixed_set_of_names() {
        let names: Vec<&str> = ALL.into_iter().map(Reason::name).collect();
        assert_eq!(names, ["oauth2Provider", "oauth2ConsoleConfig"]);
    }
}
