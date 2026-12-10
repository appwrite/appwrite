//! What the Databases routes refuse as not implemented ([`appwrite_core::unported`]): a
//! request PHP serves through a part of the module this port does not have yet, or a list this
//! process leaves to PHP while its database's connections are taken ([`Unported::ProjectLists`],
//! [`Unported::PoolWait`]).

use appwrite_core::unported::Reason;

/// Why a Databases request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// A `transactionId`: reads of a transaction's staged changes (`TransactionState`), and
    /// writes staged in one.
    Transaction,
    /// A database whose `database` DSN names another server than the project's (a dedicated
    /// database), which only PHP's database factory connects to.
    DedicatedDatabase,
    /// A join query, which PHP's `Joins` hook points at the joined collection's table.
    Join,
    /// A write of several documents at once (`documents` or `rows`).
    Bulk,
    /// A list of a project with as many lists in flight in this process as its database's pool
    /// lends one project.
    ProjectLists,
    /// A list while a caller has waited long for a connection of its database's pool.
    PoolWait,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 6] = [
    Unported::Transaction,
    Unported::DedicatedDatabase,
    Unported::Join,
    Unported::Bulk,
    Unported::ProjectLists,
    Unported::PoolWait,
];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::Transaction => "transaction",
            Unported::DedicatedDatabase => "dedicatedDatabase",
            Unported::Join => "join",
            Unported::Bulk => "bulk",
            Unported::ProjectLists => "projectLists",
            Unported::PoolWait => "poolWait",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::Transaction => "Reading within a transaction is not served here yet.",
            Unported::DedicatedDatabase => "A database on a dedicated server is not served here yet.",
            Unported::Join => "Join queries are not served here yet.",
            Unported::Bulk => "Writes of several documents at once are not served here yet.",
            Unported::ProjectLists => "This project's lists hold their share of the database's connections here.",
            Unported::PoolWait => "Lists wait long for the database's connections here.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_a_fixed_set_of_names() {
        let names: Vec<&str> = ALL.into_iter().map(Reason::name).collect();
        assert_eq!(names, ["transaction", "dedicatedDatabase", "join", "bulk", "projectLists", "poolWait"]);
    }
}
