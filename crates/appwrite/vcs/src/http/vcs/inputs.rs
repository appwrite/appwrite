use std::any::Any;
use std::sync::Arc;

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter, StaticQueries};
use serde_json::{Value, json};
use utopia_database::validator::queries::base::Queries;
use utopia_database::validator::query::base::{MethodType, QueryValidator};
use utopia_database::validator::query::{limit::Limit, offset::Offset};
use utopia_database::{Query, value};
use utopia_query::Method;
use utopia_validators::object::{Text, Validator};

pub(super) struct Directory;

impl Validator for Directory {
    fn description(&self) -> String {
        "Value must be a directory inside the repository, at most 256 chars long, without `..` or `.git` segments or control characters.".into()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|path| {
            path.chars().count() <= 256
                && !path.bytes().any(|b| b.is_ascii_control())
                && !path.split('/').any(|part| part == ".." || part.eq_ignore_ascii_case(".git"))
        })
    }
}

impl Parameter for Directory {
    fn metadata(&self) -> Value {
        super::Field::Directory.metadata()
    }
}

impl Input for Directory {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", self)?.unwrap_or_default())
    }
}

pub(super) struct Reference;

impl Parameter for Reference {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","max":256,"min":0,"optional":true,"default":""})
    }
}

impl Input for Reference {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(256, 0))?.unwrap_or_default())
    }
}

struct BranchCursor;

impl QueryValidator for BranchCursor {
    fn method_type(&self) -> MethodType {
        MethodType::Cursor
    }
    fn check(&self, query: &utopia_query::Query) -> bool {
        matches!(query.method(), Method::CursorAfter | Method::CursorBefore)
            && query
                .value()
                .map(value::from_query)
                .as_ref()
                .and_then(value::as_str)
                .is_some_and(|name| Text::new(256).is_valid(&name.into()))
    }
    fn description(&self) -> String {
        format!("Invalid cursor: {}", Text::new(256).description())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub(super) struct Page(pub bool);

pub(crate) struct Pagination {
    pub limit: usize,
    pub offset: usize,
    pub cursor: Option<(String, bool)>,
}

impl Parameter for Page {
    fn metadata(&self) -> Value {
        StaticQueries(if self.0 { "Branches" } else { "LimitOffset" }).metadata()
    }
}

impl Input for Page {
    type Output = Pagination;

    fn read(&self, context: &mut Context, _: &str) -> Result<Pagination> {
        let mut validators: Vec<Arc<dyn QueryValidator>> =
            vec![Arc::new(Limit::default()), Arc::new(Offset::default())];
        if self.0 {
            validators.push(Arc::new(BranchCursor));
        }
        let queries = context.queries_validated(&Queries::new(validators, 0))?;
        let cursor = queries
            .iter()
            .find(|q| matches!(q.method(), Method::CursorAfter | Method::CursorBefore))
            .and_then(|q| Some((value::to_text(&value::from_query(q.value()?)), q.method() == Method::CursorAfter)));
        let grouped = Query::group_by_type(&queries)?;
        Ok(Pagination {
            limit: grouped.limit.unwrap_or(if self.0 { 25 } else { 20 }) as usize,
            offset: grouped.offset.unwrap_or_default() as usize,
            cursor,
        })
    }
}

pub(super) struct DetectionType;

impl Parameter for DetectionType {
    fn metadata(&self) -> Value {
        super::Field::DetectionType.metadata()
    }
}

impl Input for DetectionType {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &utopia_validators::object::WhiteList::new(&["runtime", "framework"]))
    }
}

#[derive(Default)]
struct Namespace(std::sync::Mutex<&'static str>);

impl QueryValidator for Namespace {
    fn method_type(&self) -> MethodType {
        MethodType::Filter
    }
    fn check(&self, query: &utopia_query::Query) -> bool {
        let why = if query.method() != Method::Equal {
            "Only equal queries are supported for namespace"
        } else if query.attribute() != "namespace" {
            "Only namespace can be queried"
        } else if query.values().len() != 1 {
            "Namespace query must have exactly one value"
        } else if !query
            .value()
            .map(value::from_query)
            .as_ref()
            .and_then(value::as_str)
            .is_some_and(|s| Text::new(256).is_valid(&s.into()))
        {
            "Namespace query value must be a string with a maximum length of 256 characters"
        } else {
            return true;
        };
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = why;
        false
    }
    fn description(&self) -> String {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).to_string()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub(super) struct RepositoryQueries;
pub(crate) struct RepositoryPage {
    pub limit: i64,
    pub offset: i64,
    pub namespace: String,
}

impl Parameter for RepositoryQueries {
    fn metadata(&self) -> Value {
        StaticQueries("VcsRepositories").metadata()
    }
}

impl Input for RepositoryQueries {
    type Output = RepositoryPage;
    fn read(&self, context: &mut Context, _: &str) -> Result<RepositoryPage> {
        let validators: Vec<Arc<dyn QueryValidator>> =
            vec![Arc::new(Limit::default()), Arc::new(Offset::default()), Arc::new(Namespace::default())];
        let queries = context.queries_validated(&Queries::new(validators, 0))?;
        let first = |method| {
            queries
                .iter()
                .find(|q| q.method() == method)
                .and_then(|q| q.value())
                .map(|v| value::to_text(&value::from_query(v)))
        };
        Ok(RepositoryPage {
            limit: first(Method::Limit).and_then(|n| n.parse().ok()).unwrap_or(4),
            offset: first(Method::Offset).and_then(|n| n.parse().ok()).unwrap_or_default(),
            namespace: first(Method::Equal).unwrap_or_default(),
        })
    }
}
