//! A file of a multipart request, which the server has written to disk.

use serde_json::Value;

use crate::{Error, ErrorType};

#[derive(Debug, Clone)]
pub struct File {
    pub name: String,
    /// Where the file is until the request ends (`tmp_name`).
    pub path: String,
    /// The size the request gave.
    pub size: Option<i64>,
}

/// An entry of `$request->getFiles()`, whose fields are lists when the client named it `file[]`.
impl TryFrom<&Value> for File {
    type Error = Error;

    fn try_from(file: &Value) -> Result<Self, Error> {
        let field = |key: &str| match file.get(key)? {
            Value::Array(values) => values.first(),
            value => Some(value),
        };
        let text = |key: &str| field(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let path = text("tmp_name");
        if path.is_empty() {
            return Err(Error::new(ErrorType::StorageInvalidFile));
        }
        let size = field("size").and_then(|size| size.as_i64().or_else(|| size.as_str()?.parse().ok()));
        Ok(Self { name: text("name"), path, size })
    }
}
