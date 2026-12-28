pub mod bulk;
pub mod create;
pub mod decrement;
pub mod delete;
pub mod get;
pub mod increment;
pub mod list;
pub mod queries;
pub mod update;
pub mod upsert;

const DOCUMENTS_EXAMPLE: &str = r#"[{"$id":"example1","username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}]"#;
