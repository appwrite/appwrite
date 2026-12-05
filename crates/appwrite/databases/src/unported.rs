//! What the Databases routes refuse as not implemented ([`appwrite_core::unported`]): each a
//! request PHP serves through a part of the module this port does not have yet.

use appwrite_core::unported::Reason;

/// Why a Databases read was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// A `transactionId`: reads of a transaction's staged changes (`TransactionState`).
    Transaction,
    /// A database whose `database` DSN names another server than the project's (a dedicated
    /// database), which only PHP's database factory connects to.
    DedicatedDatabase,
    /// A `select` on a collection with relationship attributes, which loads related documents.
    RelationshipSelect,
    /// A join query, which PHP's `Joins` hook points at the joined collection's table.
    Join,
    /// A `ttl`: the list cache (`ListCache`), shared with PHP through Redis.
    ListCache,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 5] = [
    Unported::Transaction,
    Unported::DedicatedDatabase,
    Unported::RelationshipSelect,
    Unported::Join,
    Unported::ListCache,
];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::Transaction => "transaction",
            Unported::DedicatedDatabase => "dedicatedDatabase",
            Unported::RelationshipSelect => "relationshipSelect",
            Unported::Join => "join",
            Unported::ListCache => "listCache",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::Transaction => "Reading within a transaction is not served here yet.",
            Unported::DedicatedDatabase => "A database on a dedicated server is not served here yet.",
            Unported::RelationshipSelect => "Selecting from a collection with relationships is not served here yet.",
            Unported::Join => "Join queries are not served here yet.",
            Unported::ListCache => "Cached lists are not served here yet.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_a_fixed_set_of_names() {
        let names: Vec<&str> = ALL.into_iter().map(Reason::name).collect();
        assert_eq!(names, ["transaction", "dedicatedDatabase", "relationshipSelect", "join", "listCache"]);
    }
}
