//! A delivery as PHP's `GitHub::getEvents()` parses it, and what it may need done.

use php_std::types::numeric_key;
use serde::Serialize;
use serde_json::{Map, Value};

/// `APP_VCS_GITHUB_EMAIL`: the author of the commits Appwrite pushes.
const EMAIL: &str = "team@appwrite.io";

/// The hidden marker of the reviewer's own comments (`Reviews::REVIEWER_MARKER_NAMESPACE`).
const REVIEWER_MARKER: &str = "<!-- appwrite-hansi:";

const BUILDS: &[&str] = &["function", "site"];
const REVIEWS: &[&str] = &["reviews"];
const ALL: &[&str] = &["function", "site", "reviews"];

/// What decides whether a delivery is PHP's.
#[derive(Debug)]
pub enum Need {
    Nothing,
    Work,
    /// Work when a repository row of one of these resource types has its project in this region.
    Linked(&'static [&'static str]),
    /// Work when any row has its project here. An external pull request is also work when a row
    /// lists it, wherever its project is: every region cleans those rows.
    Closed {
        external: Option<String>,
    },
}

/// A delivery's events, for the response, and what it needs.
pub struct Delivery {
    pub events: Vec<Event>,
    pub repository: String,
    pub installation: String,
    pub need: Need,
}

/// Values PHP passes through as GitHub sent them stay JSON values.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Event {
    Push(Box<Push>),
    PullRequest(Box<PullRequest>),
    Comment(Box<Comment>),
    Installation(Installation),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Push {
    branch_created: Value,
    branch_deleted: Value,
    branch: String,
    branch_url: String,
    repository_id: String,
    repository_name: Value,
    repository_url: String,
    installation_id: String,
    commit_hash: Value,
    owner: Value,
    author_url: Value,
    author_avatar_url: Value,
    head_commit_author_name: Value,
    head_commit_author_email: Value,
    head_commit_message: Value,
    head_commit_url: Value,
    external: bool,
    pull_request_number: &'static str,
    action: &'static str,
    affected_files: Vec<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    branch: String,
    branch_url: String,
    repository_id: String,
    repository_name: Value,
    repository_url: String,
    installation_id: String,
    commit_hash: String,
    owner: Value,
    author_url: Value,
    author_avatar_url: Value,
    head_commit_url: String,
    external: bool,
    pull_request_number: Value,
    pull_request_author: Value,
    action: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    repository_id: String,
    repository_name: Value,
    owner: Value,
    installation_id: String,
    pull_request_number: i64,
    pull_request_author: Value,
    action: String,
    comment_id: i64,
    comment_kind: &'static str,
    comment_reply_to_id: i64,
    comment_body: String,
    comment_url: Value,
    comment_author: Value,
    comment_author_type: Value,
    comment_author_association: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    action: String,
    installation_id: String,
    user_name: Value,
    repositories_added: Vec<String>,
    repositories_removed: Vec<String>,
}

impl Delivery {
    /// `None` when the body is not what GitHub sends: PHP then decides what it means.
    pub fn parse(event: &str, body: &[u8]) -> Option<Self> {
        let payload: Value = serde_json::from_slice(body).ok()?;
        if !payload.is_object() {
            return None;
        }
        match event {
            "push" => Self::push(&payload),
            "pull_request" => Self::pull_request(&payload),
            "issue_comment" => Self::comment(&payload, "issue"),
            "pull_request_review_comment" => Self::comment(&payload, "review"),
            "installation" | "installation_repositories" => Self::installation(&payload, event),
            _ => Some(Self::ignored()),
        }
    }

    /// An event PHP parses to nothing.
    fn ignored() -> Self {
        Self { events: Vec::new(), repository: String::new(), installation: String::new(), need: Need::Nothing }
    }

    fn push(payload: &Value) -> Option<Self> {
        let repository = id(payload, "/repository/id")?;
        let installation = id(payload, "/installation/id")?;
        let reference = text(payload, "/ref")?;
        let branch = reference.strip_prefix("refs/heads/").unwrap_or(&reference).to_owned();
        let repository_url = text(payload, "/repository/html_url")?;
        let deleted = value(payload, "/deleted", false.into());
        let email = value(payload, "/head_commit/author/email", "".into());

        let need = if deleted == Value::Bool(true) || email.as_str() == Some(EMAIL) {
            Need::Nothing
        } else {
            Need::Linked(BUILDS)
        };
        let push = Push {
            branch_created: value(payload, "/created", false.into()),
            branch_deleted: deleted,
            branch_url: branch_url(&repository_url, &branch),
            branch,
            repository_id: repository.clone(),
            repository_name: value(payload, "/repository/name", "".into()),
            repository_url,
            installation_id: installation.clone(),
            commit_hash: value(payload, "/after", "".into()),
            owner: value(payload, "/repository/owner/name", "".into()),
            author_url: value(payload, "/sender/html_url", "".into()),
            author_avatar_url: value(payload, "/sender/avatar_url", "".into()),
            head_commit_author_name: value(payload, "/head_commit/author/name", "".into()),
            head_commit_author_email: email,
            head_commit_message: value(payload, "/head_commit/message", "".into()),
            head_commit_url: value(payload, "/head_commit/url", "".into()),
            external: false,
            pull_request_number: "",
            action: "",
            affected_files: affected_files(payload),
        };
        Some(Self { events: vec![Event::Push(Box::new(push))], repository, installation, need })
    }

    fn pull_request(payload: &Value) -> Option<Self> {
        let repository = id(payload, "/repository/id")?;
        let installation = id(payload, "/installation/id")?;
        let action = text(payload, "/action")?;
        let number = value(payload, "/number", "".into());
        let external = value(payload, "/pull_request/head/user/login", "".into())
            != value(payload, "/pull_request/base/user/login", "".into());

        let need = match action.as_str() {
            "opened" | "reopened" => Need::Linked(ALL),
            // The push delivery builds a branch of the repository itself.
            "synchronize" if external => Need::Linked(ALL),
            "synchronize" | "synchronized" | "ready_for_review" => Need::Linked(REVIEWS),
            "closed" if external => Need::Closed { external: Some(id(payload, "/number")?) },
            "closed" => Need::Closed { external: None },
            _ => Need::Nothing,
        };
        let branch = text(payload, "/pull_request/head/ref")?;
        let repository_url = text(payload, "/repository/html_url")?;
        let commit_hash = text(payload, "/pull_request/head/sha")?;
        let pull_request = PullRequest {
            branch_url: branch_url(&repository_url, &branch),
            branch,
            repository_id: repository.clone(),
            repository_name: value(payload, "/repository/name", "".into()),
            head_commit_url: if repository_url.is_empty() {
                String::new()
            } else {
                format!("{repository_url}/commits/{commit_hash}")
            },
            repository_url,
            installation_id: installation.clone(),
            commit_hash,
            owner: value(payload, "/repository/owner/login", "".into()),
            author_url: value(payload, "/sender/html_url", "".into()),
            author_avatar_url: value(payload, "/pull_request/user/avatar_url", "".into()),
            external,
            pull_request_number: number,
            pull_request_author: value(payload, "/pull_request/user/login", "".into()),
            action,
        };
        Some(Self { events: vec![Event::PullRequest(Box::new(pull_request))], repository, installation, need })
    }

    fn comment(payload: &Value, kind: &'static str) -> Option<Self> {
        // Issues and pull requests share the conversation.
        let subject = if kind == "issue" {
            match payload.pointer("/issue/pull_request") {
                None | Some(Value::Null) => return Some(Self::ignored()),
                Some(Value::Object(link)) if link.is_empty() => return Some(Self::ignored()),
                Some(Value::Object(_)) => payload.pointer("/issue")?,
                Some(_) => return None,
            }
        } else {
            payload.pointer("/pull_request")?
        };
        let repository = id(payload, "/repository/id")?;
        let installation = id(payload, "/installation/id")?;
        let action = text(payload, "/action")?;
        let body = text(payload, "/comment/body")?;

        let need =
            if action == "created" && !body.contains(REVIEWER_MARKER) { Need::Linked(REVIEWS) } else { Need::Nothing };
        let comment = Comment {
            repository_id: repository.clone(),
            repository_name: value(payload, "/repository/name", "".into()),
            owner: value(payload, "/repository/owner/login", "".into()),
            installation_id: installation.clone(),
            pull_request_number: integer(subject, "/number"),
            pull_request_author: value(subject, "/user/login", "".into()),
            action,
            comment_id: integer(payload, "/comment/id"),
            comment_kind: kind,
            comment_reply_to_id: integer(payload, "/comment/in_reply_to_id"),
            comment_body: body,
            comment_url: value(payload, "/comment/html_url", "".into()),
            comment_author: value(payload, "/comment/user/login", "".into()),
            comment_author_type: value(payload, "/comment/user/type", "".into()),
            comment_author_association: value(payload, "/comment/author_association", "".into()),
        };
        Some(Self { events: vec![Event::Comment(Box::new(comment))], repository, installation, need })
    }

    fn installation(payload: &Value, event: &str) -> Option<Self> {
        let installation = id(payload, "/installation/id")?;
        let action = text(payload, "/action")?;
        let added = repository_ids(payload, "/repositories_added")?;

        let work = match event {
            "installation" => action == "deleted",
            _ => action == "added" && !added.is_empty(),
        };
        let event = Installation {
            action,
            installation_id: installation.clone(),
            user_name: value(payload, "/installation/account/login", "".into()),
            repositories_added: added,
            repositories_removed: repository_ids(payload, "/repositories_removed")?,
        };
        Some(Self {
            events: vec![Event::Installation(event)],
            repository: String::new(),
            installation,
            need: if work { Need::Work } else { Need::Nothing },
        })
    }
}

/// PHP's `$payload[...] ?? $default`: a null counts as missing.
fn value(payload: &Value, pointer: &str, default: Value) -> Value {
    payload.pointer(pointer).filter(|value| !value.is_null()).cloned().unwrap_or(default)
}

/// Text, empty when missing; `None` for any other type.
fn text(payload: &Value, pointer: &str) -> Option<String> {
    match payload.pointer(pointer) {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => None,
    }
}

/// An ID the lookups can use. A delivery without one is not GitHub's usual shape.
fn id(payload: &Value, pointer: &str) -> Option<String> {
    as_id(payload.pointer(pointer)?)
}

fn as_id(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => number.as_i64().map(|number| number.to_string()),
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}

fn integer(payload: &Value, pointer: &str) -> i64 {
    payload.pointer(pointer).and_then(Value::as_i64).unwrap_or(0)
}

fn branch_url(repository_url: &str, branch: &str) -> String {
    if repository_url.is_empty() || branch.is_empty() {
        String::new()
    } else {
        format!("{repository_url}/tree/{branch}")
    }
}

/// The files the push's commits touch, once each. PHP collects them as array keys, so a file
/// named like an integer becomes one.
fn affected_files(payload: &Value) -> Vec<Value> {
    let mut files = Map::new();
    let commits = payload.pointer("/commits").and_then(Value::as_array).into_iter().flatten();
    for commit in commits {
        for change in ["added", "removed", "modified"] {
            let paths = commit.get(change).and_then(Value::as_array).into_iter().flatten();
            for path in paths.filter_map(Value::as_str) {
                files
                    .entry(path)
                    .or_insert_with(|| numeric_key(path.as_bytes()).map_or_else(|| Value::from(path), Value::from));
            }
        }
    }
    files.into_iter().map(|(_, file)| file).collect()
}

fn repository_ids(payload: &Value, pointer: &str) -> Option<Vec<String>> {
    match payload.pointer(pointer) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Array(repositories)) => {
            repositories.iter().map(|repository| repository.get("id").and_then(as_id)).collect()
        }
        Some(_) => None,
    }
}
