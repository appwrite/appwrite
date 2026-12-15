//! The routing table: routes by HTTP method and path template, matched
//! against request paths.
//!
//! A path `/users/:id` is stored as the template `users/:::` with the param
//! `id` at segment 1. Matching tries the request's segments with
//! placeholders substituted at every combination of param positions,
//! deepest positions first, so a static segment wins over a placeholder at
//! the leftmost position where two templates differ. A route can be
//! registered under several methods and alias paths; `*` templates match a
//! path prefix; a method-agnostic wildcard catches everything else.
//!
//! PHP: `Utopia\Http\Router`; combinations are tried in the order PHP's
//! generator yields them.

mod entry;
mod r#match;

use std::collections::HashMap;

use indexmap::IndexMap;

use crate::error::{Error, Result};

use entry::Entry;
pub use r#match::{Checked, Located, Match};

/// The segment that stands for a param in a stored template.
///
/// PHP: `Router::PLACEHOLDER_TOKEN`.
pub const PLACEHOLDER: &str = ":::";
/// The path segment that matches any path suffix (`/assets/*`) or, alone,
/// any path.
///
/// PHP: `Router::WILDCARD_TOKEN`.
pub const WILDCARD: &str = "*";

/// The methods a route can be registered under.
pub const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/// How many distinct segment positions the params of all templates may take:
/// matching tries every subset of them, one bit of a `u64` mask per position.
/// PHP has no limit, but past it a deep enough path would make matching try
/// 2^64 templates or more.
pub const MAX_POSITIONS: usize = 63;

/// Path params parsed from a request path, by name.
pub type PathParams = Vec<(String, String)>;

/// The routing table: values of type `T` (an application stores [`Route`](crate::Route)s)
/// by method and path template, each with a stable id.
pub struct Router<T> {
    entries: Vec<Entry<T>>,
    /// Method -> template -> entry.
    routes: HashMap<&'static str, IndexMap<String, usize>>,
    /// Segment positions of params in any template, descending.
    positions: Vec<usize>,
    wildcard: Option<usize>,
    allow_override: bool,
}

impl<T> Default for Router<T> {
    /// An empty router.
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Router<T> {
    /// An empty router that refuses to override routes.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            routes: METHODS.iter().map(|m| (*m, IndexMap::new())).collect(),
            positions: Vec::new(),
            wildcard: None,
            allow_override: false,
        }
    }

    /// Removes every route and resets the settings.
    ///
    /// PHP: `Router::reset()`.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Whether registering a route for an already registered method and
    /// template replaces it instead of failing.
    ///
    /// PHP: `getAllowOverride()`.
    pub fn allow_override(&self) -> bool {
        self.allow_override
    }

    /// Sets whether a registration may replace an existing route.
    ///
    /// PHP: `setAllowOverride($value)`.
    pub fn set_allow_override(&mut self, allow: bool) {
        self.allow_override = allow;
    }

    fn method(method: &str) -> Option<&'static str> {
        METHODS.iter().find(|m| **m == method).copied()
    }

    /// The template of a path, its params by segment index and the positions of
    /// its placeholders: `/users/:id` gives `users/:::`, `{id: 1}` and `[1]`.
    /// A name used twice keeps its first place with the last index, as PHP's
    /// array does, while each placeholder's position counts.
    fn parse(path: &str) -> (String, IndexMap<String, usize>, Vec<usize>) {
        let mut template = String::with_capacity(path.len());
        let mut params = IndexMap::new();
        let mut positions = Vec::new();
        // array_filter drops '' and '0' segments.
        for (key, part) in path.split('/').filter(|s| !s.is_empty() && *s != "0").enumerate() {
            if key != 0 {
                template.push('/');
            }
            if part.starts_with(':') {
                template.push_str(PLACEHOLDER);
                params.insert(part.trim_start_matches(':').to_owned(), key);
                positions.push(key);
            } else {
                template.push_str(part);
            }
        }
        (template, params, positions)
    }

    /// The template of a path and its params by segment index, recording the
    /// param positions for matching.
    ///
    /// PHP: `preparePath($path)`. Positions are recorded even when
    /// registration then fails, as PHP does. Fails, recording nothing, only
    /// when the path would take the router past [`MAX_POSITIONS`] distinct
    /// positions.
    pub fn prepare(&mut self, path: &str) -> Result<(String, IndexMap<String, usize>)> {
        let (template, params, mut positions) = Self::parse(path);
        positions.retain(|position| !self.positions.contains(position));
        positions.sort_unstable();
        positions.dedup();
        let total = self.positions.len() + positions.len();
        if total > MAX_POSITIONS {
            return Err(Error::Generic(format!(
                "Route ({path}) would put params at {total} segment positions; at most {MAX_POSITIONS} are supported."
            )));
        }
        if !positions.is_empty() {
            self.positions.extend(positions);
            self.positions.sort_unstable_by(|a, b| b.cmp(a));
        }
        Ok((template, params))
    }

    /// The segment positions of params in any template, deepest first (PHP:
    /// `Router::$params`).
    pub fn positions(&self) -> &[usize] {
        &self.positions
    }

    /// Adds `params` to what route `id` reads for `template`: names already
    /// there keep their place and take the new index, as PHP's
    /// `Route::setPathParam()` merges them.
    fn merge(&mut self, id: usize, template: &str, params: IndexMap<String, usize>) {
        if params.is_empty() {
            return;
        }
        if let Some(entry) = self.entries.get_mut(id) {
            entry.params.entry(template.to_owned()).or_default().extend(params);
        }
    }

    /// Registers a value without a path (the wildcard route's storage).
    pub fn push(&mut self, value: T) -> usize {
        self.entries.push(Entry { value, params: IndexMap::new() });
        self.entries.len() - 1
    }

    /// What [`Router::insert`] checks before it stores anything: records the
    /// param positions and returns the registration to [`Router::commit`],
    /// or the error registering it would fail with.
    ///
    /// PHP: `Router::addRoute($route)` up to its `setPathParam()` calls, which
    /// come before the route is stored; a caller that makes them checks here,
    /// makes them, then commits (without checking again, as PHP stores the
    /// route over anything those calls registered).
    pub fn check(&mut self, methods: &[&str], path: &str) -> Result<Checked> {
        let (template, params) = self.prepare(path)?;
        let primary = methods.first().copied().unwrap_or("");
        let Some(method) = Self::method(primary) else {
            return Err(Error::Generic(format!("Method ({primary}) not supported.")));
        };
        if self.routes[method].contains_key(&template) && !self.allow_override {
            return Err(Error::Generic(format!("Route for ({method}:{template}) already registered.")));
        }
        let mut resolved = vec![method];
        for extra in &methods[1.min(methods.len())..] {
            let Some(m) = Self::method(extra) else {
                return Err(Error::Generic(format!("Method ({extra}) not supported.")));
            };
            if path.is_empty() {
                return Err(Error::Generic(
                    "Additional route methods are not supported for the wildcard route.".into(),
                ));
            }
            if self.routes[m].contains_key(&template) && !self.allow_override {
                return Err(Error::Generic(format!("Route for ({m}:{template}) already registered.")));
            }
            resolved.push(m);
        }
        Ok(Checked { template, params, methods: resolved })
    }

    /// Stores a registration [`Router::check`] passed, for `value`, and
    /// returns its id.
    pub fn commit(&mut self, checked: Checked, value: T) -> usize {
        let id = self.push(value);
        self.store(id, checked);
        id
    }

    /// Registers `value` for `path` under every method of `methods` (the
    /// first is the primary one) and returns its id.
    ///
    /// Fails when a method is not one of [`METHODS`], or when the template
    /// is already registered for a method and overriding is not allowed.
    ///
    /// PHP: `Router::addRoute($route)`.
    pub fn insert(&mut self, methods: &[&str], path: &str, value: T) -> Result<usize> {
        let checked = self.check(methods, path)?;
        Ok(self.commit(checked, value))
    }

    /// What [`Router::alias`] checks before it stores anything, as
    /// [`Router::check`] is to [`Router::insert`].
    ///
    /// PHP: `Router::addRouteAlias($path, $route)` up to its `setPathParam()`
    /// calls.
    pub fn check_alias(&mut self, methods: &[&str], path: &str) -> Result<Checked> {
        let (template, params) = self.prepare(path)?;
        let mut resolved = Vec::with_capacity(methods.len());
        for method in methods {
            let Some(m) = Self::method(method) else {
                return Err(Error::Generic(format!("Method ({method}) not supported.")));
            };
            if self.routes[m].contains_key(&template) && !self.allow_override {
                return Err(Error::Generic(format!("Route for ({m}:{template}) already registered.")));
            }
            resolved.push(m);
        }
        Ok(Checked { template, params, methods: resolved })
    }

    /// Stores an alias [`Router::check_alias`] passed for route `id`; fails
    /// only for an `id` no route has.
    pub fn commit_alias(&mut self, id: usize, checked: Checked) -> Result<()> {
        if id >= self.entries.len() {
            return Err(Error::Generic(format!("No route has the id {id}.")));
        }
        self.store(id, checked);
        Ok(())
    }

    /// Also registers route `id` for `path` under `methods`, with the same
    /// errors as [`Router::insert`] (and one for an `id` no route has).
    ///
    /// PHP: `Router::addRouteAlias($path, $route)`.
    pub fn alias(&mut self, id: usize, methods: &[&str], path: &str) -> Result<()> {
        if id >= self.entries.len() {
            return Err(Error::Generic(format!("No route has the id {id}.")));
        }
        let checked = self.check_alias(methods, path)?;
        self.commit_alias(id, checked)
    }

    /// Stores route `id` for a checked registration, its params merged.
    fn store(&mut self, id: usize, checked: Checked) {
        let Checked { template, params, methods } = checked;
        self.merge(id, &template, params);
        for m in methods {
            if let Some(table) = self.routes.get_mut(m) {
                table.insert(template.clone(), id);
            }
        }
    }

    /// Sets the route used when nothing else matches, for any method.
    ///
    /// PHP: `setWildcard($route)`.
    pub fn set_wildcard(&mut self, id: Option<usize>) {
        self.wildcard = id;
    }

    /// The value of a route.
    pub fn get(&self, id: usize) -> Option<&T> {
        self.entries.get(id).map(|e| &e.value)
    }

    /// The value of a route, mutably.
    pub fn get_mut(&mut self, id: usize) -> Option<&mut T> {
        self.entries.get_mut(id).map(|e| &mut e.value)
    }

    /// The templates registered for `method`, each with its route id; `None`
    /// for a method outside [`METHODS`].
    ///
    /// PHP: `getRoutes()`.
    pub fn routes(&self, method: &str) -> Option<&IndexMap<String, usize>> {
        Self::method(method).and_then(|m| self.routes.get(m))
    }

    fn found(&self, id: usize, params: PathParams) -> Match<'_, T> {
        Match { route: &self.entries[id].value, id, params }
    }

    /// The route for `method` and `path`, with its path params.
    ///
    /// Templates are tried first, static segments preferred over params;
    /// then a `/*` route for the method, then `prefix/*` routes from the
    /// shortest prefix to the longest, and finally the wildcard route. A
    /// method outside [`METHODS`] only matches the wildcard route.
    ///
    /// PHP: `Router::match($method, $path)`.
    pub fn find(&self, method: &str, path: &str) -> Option<Match<'_, T>> {
        Some(match self.locate(method, path)? {
            Located::Template { id, template } => self.found(id, self.resolve(id, path, template)),
            Located::Wildcard { id, .. } | Located::Fallback { id } => self.found(id, Vec::new()),
        })
    }

    /// Where [`Router::find`] lands for `method` and `path`, and the
    /// template it stores the route under, without reading the params: for a
    /// caller that keeps the routes (and reads their params) itself.
    pub fn locate(&self, method: &str, path: &str) -> Option<Located<'_>> {
        let fallback = || self.wildcard.map(|id| Located::Fallback { id });
        let Some(table) = Self::method(method).and_then(|m| self.routes.get(m)) else {
            return fallback();
        };
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        // The mask bit of each segment that a param position falls on: the positions within
        // the path, deepest first, take bits 0, 1, ... as they are the elements of PHP's
        // combinations(). Registration keeps them within MAX_POSITIONS, so the mask fits;
        // should that ever not hold, only the static template is tried rather than ~2^64.
        let mut bits = vec![0u64; parts.len()];
        let within = self.positions.iter().filter(|&&position| position < parts.len());
        let mut count = 0;
        if within.clone().count() <= MAX_POSITIONS {
            for &position in within {
                bits[position] = 1 << count;
                count += 1;
            }
        }
        let mut template = String::with_capacity(path.len() + 8);
        // Every subset of the positions, in the order PHP's combinations() yields them.
        let combinations: u64 = 1u64 << count;
        let mut mask: u64 = 0;
        loop {
            template.clear();
            for (i, (part, bit)) in parts.iter().zip(&bits).enumerate() {
                if i > 0 {
                    template.push('/');
                }
                template.push_str(if bit & mask != 0 { PLACEHOLDER } else { part });
            }
            if let Some((stored, &id)) = table.get_key_value(template.as_str()) {
                return Some(Located::Template { id, template: stored });
            }
            mask += 1;
            if mask >= combinations {
                break;
            }
        }
        if let Some((stored, &id)) = table.get_key_value(WILDCARD) {
            return Some(Located::Wildcard { id, template: stored });
        }
        let mut current = String::with_capacity(path.len() + WILDCARD.len() + 1);
        for part in &parts {
            current.push_str(part);
            current.push('/');
            let prefix = current.len();
            current.push_str(WILDCARD);
            if let Some((stored, &id)) = table.get_key_value(current.as_str()) {
                return Some(Located::Wildcard { id, template: stored });
            }
            current.truncate(prefix);
        }
        fallback()
    }

    /// The path params of route `id` in `url`, read at the segment positions
    /// recorded for `template`. Segments are counted without dropping empty
    /// ones.
    ///
    /// PHP: `Route::resolveParams($url, $template)`.
    pub fn resolve(&self, id: usize, url: &str, template: &str) -> PathParams {
        let entry = &self.entries[id];
        let params = if template.is_empty() {
            entry.params.get(template).or_else(|| entry.params.values().next())
        } else {
            entry.params.get(template)
        };
        let Some(params) = params else { return Vec::new() };
        let parts: Vec<&str> = url.trim_start_matches('/').split('/').collect();
        params.iter().filter_map(|(name, &index)| parts.get(index).map(|v| (name.clone(), (*v).to_owned()))).collect()
    }

    /// Registers `value` for one method and `path`, for applications that
    /// build routes at startup.
    ///
    /// # Panics
    ///
    /// When [`Router::insert`] fails, such as for a route already
    /// registered.
    pub fn add(&mut self, method: http::Method, path: &str, value: T) {
        if let Err(e) = self.insert(&[method.as_str()], path, value) {
            panic!("{e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_params_match_as_in_php() {
        // PHP has no depth limit: a param at segment 100 registers and matches.
        let mut r = Router::new();
        let deep = format!("{}/:last", "/s".repeat(100));
        r.insert(&["GET"], &deep, "deep").unwrap();
        let m = r.find("GET", &format!("{}/x", "/s".repeat(100))).unwrap();
        assert_eq!(*m.route, "deep");
        assert_eq!(m.params, vec![("last".to_owned(), "x".to_owned())]);
        assert_eq!(r.positions(), &[100]);
    }

    #[test]
    fn too_many_positions_are_refused_without_recording() {
        let mut r = Router::new();
        for depth in 0..MAX_POSITIONS {
            r.insert(&["GET"], &format!("{}/:p", "/s".repeat(depth)), depth).unwrap();
        }
        assert_eq!(r.positions().len(), MAX_POSITIONS);
        let path = format!("{}/:p", "/s".repeat(MAX_POSITIONS));
        let e = r.insert(&["GET"], &path, 0).unwrap_err();
        assert!(e.to_string().contains("at most 63 are supported"), "{e}");
        assert_eq!(r.positions().len(), MAX_POSITIONS);
        let e = r.alias(0, &["POST"], &path).unwrap_err();
        assert!(e.to_string().contains("at most 63 are supported"), "{e}");
        // A position already taken is no new one.
        r.insert(&["POST"], &format!("{}/:q", "/s".repeat(MAX_POSITIONS - 1)), 1).unwrap();
        let m = r.find("GET", &format!("{}/x", "/s".repeat(MAX_POSITIONS - 1))).unwrap();
        assert_eq!(*m.route, MAX_POSITIONS - 1);
    }

    #[test]
    fn positions_are_recorded_when_registration_fails() {
        let mut r = Router::new();
        r.insert(&["GET"], "/a/:x", 1).unwrap();
        assert!(r.insert(&["GET"], "/a/:y", 2).is_err());
        assert!(r.insert(&["HEAD"], "/b/c/:z", 3).is_err());
        assert_eq!(r.positions(), &[2, 1]);
        let (template, params) = r.prepare("/0/:id//x/:id/:other").unwrap();
        assert_eq!(template, ":::/x/:::/:::");
        assert_eq!(params.into_iter().collect::<Vec<_>>(), vec![("id".to_owned(), 2), ("other".to_owned(), 3)]);
        assert_eq!(r.positions(), &[3, 2, 1, 0]);
    }

    #[test]
    fn alias_params_merge_as_php_route_does() {
        // Route::setPathParam() adds to what the route holds for a template, so an alias with
        // the same template under another name resolves both names.
        let mut r = Router::new();
        let id = r.insert(&["GET"], "/a/:x", "a").unwrap();
        r.set_allow_override(true);
        r.alias(id, &["GET"], "/a/:y").unwrap();
        let m = r.find("GET", "/a/1").unwrap();
        assert_eq!(m.params, vec![("x".to_owned(), "1".to_owned()), ("y".to_owned(), "1".to_owned())]);
        assert!(r.alias(9, &["GET"], "/b").is_err());
    }

    #[test]
    fn check_stores_nothing() {
        let mut r = Router::new();
        r.insert(&["GET"], "/taken", 1).unwrap();
        let checked = r.check(&["POST", "PUT"], "/a/:id").unwrap();
        assert_eq!(checked.template(), "a/:::");
        assert_eq!(checked.params().get("id"), Some(&1));
        assert_eq!(r.positions(), &[1]);
        assert!(r.find("POST", "/a/1").is_none());
        let e = r.check(&["POST", "GET"], "/taken").unwrap_err();
        assert_eq!(e.to_string(), "Route for (GET:taken) already registered.");
        let e = r.check(&["GET", "POST"], "").unwrap_err();
        assert_eq!(e.to_string(), "Additional route methods are not supported for the wildcard route.");
        assert!(r.check(&[], "/x").is_err());
        let alias = r.check_alias(&["GET", "DELETE"], "/b/:x").unwrap();
        assert_eq!(alias.template(), "b/:::");
        assert!(r.find("GET", "/b/1").is_none());
        // Committed without checking again, as PHP stores over what came in between.
        r.insert(&["POST"], "/a/:other", 2).unwrap();
        let id = r.commit(checked, 3);
        assert_eq!(r.find("POST", "/a/1").map(|m| *m.route), Some(3));
        assert_eq!(r.find("PUT", "/a/1").map(|m| m.id), Some(id));
        r.commit_alias(id, alias).unwrap();
        assert_eq!(r.find("DELETE", "/b/1").map(|m| *m.route), Some(3));
        let e = r.check_alias(&["HEAD"], "/b").unwrap_err();
        assert_eq!(e.to_string(), "Method (HEAD) not supported.");
    }

    #[test]
    fn locate_names_the_stored_template() {
        let mut r = Router::new();
        let users = r.insert(&["GET"], "/v1/users/:userId", "get").unwrap();
        let assets = r.insert(&["GET"], "/assets/*", "assets").unwrap();
        let root = r.insert(&["POST"], "*", "root").unwrap();
        let fallback = r.push("fallback");
        assert_eq!(r.locate("GET", "/v1/users/abc"), Some(Located::Template { id: users, template: "v1/users/:::" }));
        assert_eq!(r.locate("GET", "/assets/a/b"), Some(Located::Wildcard { id: assets, template: "assets/*" }));
        assert_eq!(r.locate("POST", "/anything"), Some(Located::Wildcard { id: root, template: "*" }));
        assert_eq!(r.locate("GET", "/nothing"), None);
        r.set_wildcard(Some(fallback));
        assert_eq!(r.locate("GET", "/nothing"), Some(Located::Fallback { id: fallback }));
        assert_eq!(r.locate("HEAD", "/v1/users/abc").map(|l| l.id()), Some(fallback));
        // A request for `*` itself is a template match, as in PHP.
        assert_eq!(r.locate("POST", "/*"), Some(Located::Template { id: root, template: "*" }));
    }

    #[test]
    fn static_wins() {
        let mut r = Router::new();
        r.add(http::Method::GET, "/v1/users/:userId", "get");
        r.add(http::Method::GET, "/v1/users/identities", "identities");
        r.add(http::Method::DELETE, "/v1/users/identities/:identityId", "delete-identity");
        r.add(http::Method::GET, "/v1/users/:userId/sessions", "sessions");
        r.add(http::Method::GET, "/v1/users", "list");

        let m = r.find("GET", "/v1/users/identities").unwrap();
        assert_eq!(*m.route, "identities");
        let m = r.find("GET", "/v1/users/abc/").unwrap();
        assert_eq!(*m.route, "get");
        assert_eq!(m.params, vec![("userId".to_owned(), "abc".to_owned())]);
        let m = r.find("GET", "/v1/users/identities/sessions").unwrap();
        assert_eq!(*m.route, "sessions");
        let m = r.find("GET", "//v1//users").unwrap();
        assert_eq!(*m.route, "list");
        assert!(r.find("POST", "/v1/users/abc").is_none());
    }

    #[test]
    fn overlapping_templates() {
        for order in [["enum", "relationship"], ["relationship", "enum"]] {
            let mut r = Router::new();
            for name in order {
                let path = if name == "enum" {
                    "/v1/databases/:databaseId/collections/:collectionId/attributes/enum/:key"
                } else {
                    "/v1/databases/:databaseId/collections/:collectionId/attributes/:key/relationship"
                };
                r.insert(&["PATCH"], path, name).unwrap();
            }
            let m = r.find("PATCH", "/v1/databases/db/collections/col/attributes/enum/relationship").unwrap();
            assert_eq!(*m.route, "enum");
            assert!(m.params.contains(&("key".to_owned(), "relationship".to_owned())));
        }
    }
}
