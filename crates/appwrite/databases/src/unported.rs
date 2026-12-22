//! What the Databases routes refuse as not implemented ([`appwrite_core::unported`]): a
//! request PHP serves through a part of the module this port does not have yet, or a list this
//! process leaves to PHP while its database's connections are taken ([`Unported::ProjectLists`],
//! [`Unported::PoolWait`]), or answers as timed out while its project's lists time out
//! ([`TimingOut`]).

use appwrite_core::unported::Reason;

/// Why a Databases request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unported {
    /// A `transactionId`: a read or a staged write that needs what the port of `TransactionState`
    /// does not replay, a staged single write of a collection with relationships, or a staged
    /// increment or decrement of its own route.
    Transaction,
    /// The commit of a transaction with a staged update or upsert that sets permissions.
    TransactionPermissions,
    /// A database whose `database` DSN names another server than the project's (a dedicated
    /// database), which only PHP's database factory connects to.
    DedicatedDatabase,
    /// A join query, which PHP's `Joins` hook points at the joined collection's table.
    Join,
    /// A write of several documents at once (`documents` or `rows`).
    Bulk,
    /// An update containing an operator.
    Operator,
    /// A delete on a collection with relationships, or a write setting a relationship attribute.
    RelationshipWrite,
    /// A payload outside the single writes served live.
    WriteShape,
    /// An adapter without upserts, including the shadow overlay.
    UpsertAdapter,
    /// A list of a project with as many lists in flight in this process as its database's pool
    /// lends one project.
    ProjectLists,
    /// A list while a caller has waited long for a connection of its database's pool.
    PoolWait,
    /// Cloud's database response includes replica details resolved by PHP.
    DatabaseReplicas,
    /// A schema type without a Rust response model.
    SchemaModel,
    /// A schema change whose job goes to a queue this process's broker does not send to.
    WorkerQueue,
    /// Cloud's collections API leaves a TablesDB database's tables to PHP, which refuses them.
    DatabaseType,
}

/// Every reason, in declaration order.
pub const ALL: [Unported; 15] = [
    Unported::Transaction,
    Unported::TransactionPermissions,
    Unported::DedicatedDatabase,
    Unported::Join,
    Unported::Bulk,
    Unported::Operator,
    Unported::RelationshipWrite,
    Unported::WriteShape,
    Unported::UpsertAdapter,
    Unported::ProjectLists,
    Unported::PoolWait,
    Unported::DatabaseReplicas,
    Unported::SchemaModel,
    Unported::WorkerQueue,
    Unported::DatabaseType,
];

impl Reason for Unported {
    fn name(self) -> &'static str {
        match self {
            Unported::Transaction => "transaction",
            Unported::TransactionPermissions => "transactionPermissions",
            Unported::DedicatedDatabase => "dedicatedDatabase",
            Unported::Join => "join",
            Unported::Bulk => "bulk",
            Unported::Operator => "operator",
            Unported::RelationshipWrite => "relationshipWrite",
            Unported::WriteShape => "writeShape",
            Unported::UpsertAdapter => "upsertAdapter",
            Unported::ProjectLists => "projectLists",
            Unported::PoolWait => "poolWait",
            Unported::DatabaseReplicas => "databaseReplicas",
            Unported::SchemaModel => "schemaModel",
            Unported::WorkerQueue => "workerQueue",
            Unported::DatabaseType => "databaseType",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Unported::Transaction => "This request within a transaction is not served here yet.",
            Unported::TransactionPermissions => "Commits that set permissions are not served here yet.",
            Unported::DedicatedDatabase => "A database on a dedicated server is not served here yet.",
            Unported::Join => "Join queries are not served here yet.",
            Unported::UpsertAdapter => "This database adapter cannot upsert documents.",
            Unported::Bulk => "Writes of several documents at once are not served here yet.",
            Unported::Operator => "Updates with operators are served by PHP.",
            Unported::RelationshipWrite => "Writes that can change relationships are served by PHP.",
            Unported::WriteShape => "This write is served by PHP.",
            Unported::ProjectLists => "This project's lists hold their share of the database's connections here.",
            Unported::PoolWait => "Lists wait long for the database's connections here.",
            Unported::DatabaseReplicas => "Cloud database replica details are served by PHP.",
            Unported::SchemaModel => "This schema model is served by PHP.",
            Unported::WorkerQueue => "Schema changes of this project are served by PHP.",
            Unported::DatabaseType => "Collections of a TablesDB database are served by PHP.",
        }
    }
}

/// A list answered `database_timeout` at once, where it would be left to PHP under pool
/// pressure ([`Unported::PoolWait`]), while its project's lists on its database time out here:
/// PHP would time out on it too. A list over its project's share ([`Unported::ProjectLists`])
/// is still left to PHP. Only counted (`unported.requests`), never named in a response, so PHP
/// is not sent it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingOut;

impl Reason for TimingOut {
    fn name(self) -> &'static str {
        "timingOut"
    }

    fn message(self) -> &'static str {
        "This project's lists time out on the database here."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_a_fixed_set_of_names() {
        let names: Vec<&str> = ALL.into_iter().map(Reason::name).collect();
        assert_eq!(
            names,
            [
                "transaction",
                "transactionPermissions",
                "dedicatedDatabase",
                "join",
                "bulk",
                "operator",
                "relationshipWrite",
                "writeShape",
                "upsertAdapter",
                "projectLists",
                "poolWait",
                "databaseReplicas",
                "schemaModel",
                "workerQueue",
                "databaseType",
            ]
        );
    }
}
