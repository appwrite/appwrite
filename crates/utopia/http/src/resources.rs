//! The container resources are injected from.
//!
//! PHP: `Utopia\DI\Container`.

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};

/// An injectable resource: any shared value, read back by type with
/// [`Scope::resource`](crate::Scope::resource).
pub type Resource = Arc<dyn Any + Send + Sync>;

/// A container of resources by name, falling back to a parent container.
///
/// The application's static resources are the parent of every request's
/// context.
///
/// PHP: `Utopia\DI\Container`.
#[derive(Default)]
pub struct Resources {
    values: Mutex<Bindings>,
    parent: Option<Arc<Resources>>,
}

/// Every request binds these two names. Keep them inline so a context
/// with no application-defined resources needs no hash table allocation.
#[derive(Default)]
struct Bindings {
    request: Option<Resource>,
    response: Option<Resource>,
    other: HashMap<String, Resource>,
}

impl std::fmt::Debug for Resources {
    /// Shows the registered names and the parent.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = self
            .values
            .lock()
            .map(|v| {
                let mut names: Vec<_> = v.other.keys().cloned().collect();
                if v.request.is_some() {
                    names.push("request".to_owned());
                }
                if v.response.is_some() {
                    names.push("response".to_owned());
                }
                names
            })
            .unwrap_or_default();
        f.debug_struct("Resources").field("names", &names).field("parent", &self.parent).finish()
    }
}

impl Resources {
    /// An empty container without a parent.
    pub fn new() -> Self {
        Self::default()
    }

    /// A child container: lookups fall through to `parent`.
    pub fn child(parent: Arc<Resources>) -> Self {
        Self { parent: Some(parent), ..Self::default() }
    }

    /// Registers `value` under `name`, replacing any value of that name in
    /// this container (the parent is untouched).
    ///
    /// PHP: `set($name, fn () => $value)`.
    pub fn set(&self, name: &str, value: Resource) {
        if let Ok(mut v) = self.values.lock() {
            match name {
                "request" => v.request = Some(value),
                "response" => v.response = Some(value),
                _ => {
                    v.other.insert(name.to_owned(), value);
                }
            }
        }
    }

    /// Register the two placeholders together before running request hooks.
    pub(crate) fn bind_request(&self) {
        if let Ok(mut v) = self.values.lock() {
            v.request = Some(Arc::new(()));
            v.response = Some(Arc::new(()));
        }
    }

    /// The resource named `name`, looked up here and then in the parents;
    /// [`Error::NotFound`] when none has it.
    ///
    /// PHP: `get($name)`.
    pub fn get(&self, name: &str) -> Result<Resource> {
        if let Some(v) = self.values.lock().ok().and_then(|v| match name {
            "request" => v.request.clone(),
            "response" => v.response.clone(),
            _ => v.other.get(name).cloned(),
        }) {
            return Ok(v);
        }
        match &self.parent {
            Some(parent) => parent.get(name),
            None => Err(Error::NotFound(name.to_owned())),
        }
    }

    /// Whether a resource named `name` is registered here or in a parent.
    ///
    /// PHP: `has($name)`.
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_ok()
    }

    pub(crate) fn resolve(&self, names: &[String]) -> Result<Vec<Resource>> {
        names.iter().map(|n| self.get(n)).collect()
    }
}
