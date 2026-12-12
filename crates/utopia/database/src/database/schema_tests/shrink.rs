//! PHP: `Indexes\ShrinkTest::testAShrinkDispatchesNoIndexEvent()` of every
//! operation, on Memory and on SQLite, plain and under shared tables.

use super::{Operation, assert_no_index_event, heard_people, listen_past_the_indexes};
use crate::database::Database;
use crate::database::testing::block_on;

#[derive(Debug, Clone, Copy)]
enum Backend {
    Memory,
    #[cfg(feature = "sqlite")]
    Sqlite,
    #[cfg(feature = "sqlite")]
    SharedSqlite,
}

impl Backend {
    const ALL: &[Backend] = &[
        Backend::Memory,
        #[cfg(feature = "sqlite")]
        Backend::Sqlite,
        #[cfg(feature = "sqlite")]
        Backend::SharedSqlite,
    ];

    async fn database(self) -> Database {
        match self {
            Backend::Memory => super::memory::memory().await.1,
            #[cfg(feature = "sqlite")]
            Backend::Sqlite => super::sqlite::sqlite(false).await.2,
            #[cfg(feature = "sqlite")]
            Backend::SharedSqlite => super::sqlite::sqlite(true).await.2,
        }
    }
}

#[test]
fn a_shrink_dispatches_no_index_event() {
    block_on(async {
        for &backend in Backend::ALL {
            for operation in Operation::ALL {
                let database = backend.database().await;
                heard_people(&database).await;
                operation.setup(&database).await;
                let recorder = listen_past_the_indexes(&database, operation.removed()).await;

                operation.run(&database).await;

                let context = format!("{operation:?} on {backend:?}");
                assert_no_index_event(&database, &recorder, operation.event(), &context).await;
            }
        }
    });
}
