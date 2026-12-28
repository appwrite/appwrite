use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{Parameter, SdkOptions};
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::GROUPS;
use crate::write::WRITE_LIMITS;

struct Texts;
impl Parameter for Texts {
    fn metadata(&self) -> Value {
        json!({
            "default": [], "validator": "EmbeddingTexts", "injections": ["plan"],
            "example": r#"["Appwrite helps developers build applications.","Find documents with semantic search."]"#,
        })
    }
}

struct Model;
impl Parameter for Model {
    fn metadata(&self) -> Value {
        json!({
            "default": "nomic-embed-text", "optional": true, "validator": "WhiteList",
            "values": ["nomic-embed-text", "all-minilm"], "enum": {"name": "EmbeddingModel"},
        })
    }
}

params! { spec Params {
    param!("texts", Texts, "Array of text to generate embeddings."),
    param!("model", Model, "The embedding model to use for generating vector embeddings."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/embeddings/text",
    namespace: "embeddings",
    name: "createTextEmbeddings",
    sdk: "createTextEmbeddings",
    scopes: &["embeddings.write"],
    audit: Some(Audit { event: "embedding.create", resource: "embeddings/text" }),
    groups: GROUPS,
    labels: Labels {
        resource_type: Some("embeddingsText"),
        usage_resource: "database/embeddings/text",
        abuse: WRITE_LIMITS,
        ..Labels::NONE
    },
    summary: "Create text embeddings",
    description: "/docs/references/embeddings/create-text-embeddings.md",
    group: "embeddings",
    auth: &["Admin", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "embeddingList")],
    sdk_options: SdkOptions::Overloads {
        deprecated: None,
        summary: Some("Create Text Embedding"),
        parameters: &[Required("texts"), Optional("model")],
        additional: &[],
    },
    serve: Php,
);
