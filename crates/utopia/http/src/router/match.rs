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
