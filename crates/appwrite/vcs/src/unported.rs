//! Why a delivery is left to PHP ([`appwrite_core::unported`]).

use appwrite_core::unported::Reason;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// By design: something in this region is to be built, reviewed or unlinked.
    Work,
    /// The secret is missing here or does not match. PHP decides, so a stale secret on this
    /// process loses no delivery.
    Signature,
    Payload,
    /// This process does not know its region's databases, or the edition cannot reach the others.
    Region,
    /// A read failed, so whether there is work is unknown.
    Lookup,
    Provider,
}

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Self::Work => "vcsWork",
            Self::Signature => "vcsSignature",
            Self::Payload => "vcsPayload",
            Self::Region => "vcsRegion",
            Self::Lookup => "vcsLookup",
            Self::Provider => "vcsProvider",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::Work => "Builds, reviews and installation changes are not served here.",
            Self::Signature => "The webhook signature could not be verified here.",
            Self::Payload => "The webhook payload could not be read here.",
            Self::Region => "The region's configuration is incomplete here.",
            Self::Provider => "PHP handles this provider request.",
            Self::Lookup => "The linked repositories could not be read here.",
        }
    }
}
