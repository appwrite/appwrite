use indexmap::IndexMap;

use crate::router::PathParams;

/// A matched route and its path params.
///
/// PHP: `RouteMatch`.
#[derive(Debug)]
pub struct Match<'a, T> {
    /// The matched route's value.
    pub route: &'a T,
    /// The route's id in the router.
    pub id: usize,
    /// The path params, by name.
    pub params: PathParams,
}

/// Where a request path lands ([`Router::locate`](crate::Router::locate)): the
/// route's id and the template it is stored under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Located<'a> {
    /// A template of the method, params substituted, matched the path: the
    /// route's path params are read from the path at that template's
    /// positions ([`Router::resolve`](crate::Router::resolve)).
    Template {
        /// The route's id.
        id: usize,
        /// The template, as stored.
        template: &'a str,
    },
    /// A `*` or `prefix/*` template of the method matched: no path params.
    Wildcard {
        /// The route's id.
        id: usize,
        /// The template, as stored.
        template: &'a str,
    },
    /// Nothing of the method matched (or the method is not one of
    /// [`METHODS`](crate::METHODS)): the method-agnostic wildcard route.
    Fallback {
        /// The route's id.
        id: usize,
    },
}

impl Located<'_> {
    /// The route's id.
    pub fn id(&self) -> usize {
        match *self {
            Self::Template { id, .. } | Self::Wildcard { id, .. } | Self::Fallback { id } => id,
        }
    }
}

/// A registration [`Router::check`](crate::Router::check) or
/// [`Router::check_alias`](crate::Router::check_alias) passed, to store with
/// [`Router::commit`](crate::Router::commit) or
/// [`Router::commit_alias`](crate::Router::commit_alias).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub(super) template: String,
    pub(super) params: IndexMap<String, usize>,
    pub(super) methods: Vec<&'static str>,
}

impl Checked {
    /// The template the path is stored under.
    pub fn template(&self) -> &str {
        &self.template
    }

    /// The path's params by segment index.
    pub fn params(&self) -> &IndexMap<String, usize> {
        &self.params
    }
}
