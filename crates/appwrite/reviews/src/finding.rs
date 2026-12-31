//! A finding the review service reports with a completed review.
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::unique_id;
use serde_json::Value as Json;
use utopia_database::{Document, Value};

use crate::service::{invalid, member, word};

const SEVERITIES: &[&str] = &["info", "minor", "major", "critical"];
const STATUSES: &[&str] = &["posted", "dropped"];

pub(crate) struct Finding {
    path: String,
    start_line: i64,
    end_line: i64,
    severity: String,
    category: String,
    title: String,
    body: String,
    suggestion: String,
    status: String,
    drop_reason: String,
    provider_comment_id: String,
}

impl Finding {
    pub(crate) fn read_all(entries: &[(String, Json)]) -> Result<Vec<Self>> {
        entries
            .iter()
            .map(|(index, entry)| {
                Self::read(entry).ok_or_else(|| {
                    invalid(format!("Finding {index} is invalid: it needs path, startLine, endLine (from startLine), severity (info, minor, major, critical), category, title and body, with an optional suggestion, status (posted or dropped), dropReason and providerCommentId (a number, or a string on providers whose IDs are strings)."))
                })
            })
            .collect()
    }

    fn read(entry: &Json) -> Option<Self> {
        let text = |key, size| word(entry, key, size).map(str::to_owned);
        let optional = |key, size| match member(entry, key) {
            None => Some(String::new()),
            Some(value) => value.as_str().filter(|text| text.len() <= size).map(str::to_owned),
        };
        let one_of = |value: &str, values: &[&str]| values.contains(&value).then(|| value.to_owned());
        let start_line = entry.get("startLine")?.as_i64().filter(|line| *line > 0)?;
        Some(Self {
            path: text("path", 2048)?,
            start_line,
            end_line: entry.get("endLine")?.as_i64().filter(|line| *line >= start_line)?,
            severity: one_of(entry.get("severity")?.as_str()?, SEVERITIES)?,
            category: text("category", 64)?,
            title: text("title", 1024)?,
            body: entry.get("body")?.as_str().filter(|body| body.len() <= 65535)?.to_owned(),
            suggestion: optional("suggestion", 65535)?,
            status: match member(entry, "status") {
                None => "posted".to_owned(),
                Some(status) => one_of(status.as_str()?, STATUSES)?,
            },
            drop_reason: optional("dropReason", 2048)?,
            provider_comment_id: match member(entry, "providerCommentId") {
                None => String::new(),
                Some(id) => id.as_i64().map(|id| id.to_string()).or_else(|| text("providerCommentId", 64))?,
            },
        })
    }

    /// The finding as a `reviewFindings` row of `review`.
    pub(crate) fn row(&self, review: &Document) -> Document {
        let mut row = Document::default();
        row.put("$id", unique_id().as_str().into());
        row.put("reviewId", review.id().into());
        row.put("reviewInternalId", review.sequence_text().as_str().into());
        row.put("path", self.path.as_str().into());
        row.put("startLine", Value::Int(self.start_line));
        row.put("endLine", Value::Int(self.end_line));
        row.put("severity", self.severity.as_str().into());
        row.put("category", self.category.as_str().into());
        row.put("title", self.title.as_str().into());
        row.put("body", self.body.as_str().into());
        row.put("suggestion", self.suggestion.as_str().into());
        row.put("status", self.status.as_str().into());
        row.put("dropReason", self.drop_reason.as_str().into());
        row.put("providerCommentId", self.provider_comment_id.as_str().into());
        row
    }
}
