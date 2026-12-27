pub mod bulk;
pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod queries;
pub mod update;
pub mod upsert;

const DOCUMENTS_EXAMPLE: &str =
    r#"[{"$id":"example1","embeddings":[0.12,-0.55,0.88,1.02],"metadata":{"name":"First document"}}]"#;
