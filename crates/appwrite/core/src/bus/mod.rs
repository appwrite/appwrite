//! The event bus (PHP: `Utopia\Bus`, `src/Appwrite/Bus` and `app/listeners.php`): a route
//! dispatches what happened as a typed [`Event`] and does not know who listens. Every
//! [`Listener`] of the event runs before the dispatch returns, one after the other, and none
//! can fail the route.
//!
//! [`listeners`] is CE's list. An edition gives its own with
//! [`Hooks::listeners`](crate::platform::Hooks::listeners).

pub mod events;
pub mod listeners;

use std::any::{Any, TypeId, type_name};

use utopia_span::Span;

use crate::Result;
use crate::platform::{BoxFuture, Context};

/// Something that happened, for the listeners of its type.
pub trait Event: Any + Send + Sync {
    /// The name of the type, which is PHP's class without its namespace. For logs and spans.
    fn name(&self) -> &'static str {
        short_name::<Self>()
    }
}

/// The last segment of the path of `E`.
fn short_name<E: ?Sized>() -> &'static str {
    let path = type_name::<E>();
    path.rsplit_once("::").map_or(path, |(_, name)| name)
}

/// A type of [`Event`], made by [`event`].
#[derive(Clone, Copy)]
pub struct EventType {
    id: TypeId,
    name: fn() -> &'static str,
}

/// The type `E`, for [`Listener::events`].
pub const fn event<E: Event>() -> EventType {
    EventType { id: TypeId::of::<E>(), name: short_name::<E> }
}

impl EventType {
    fn is(self, event: &dyn Event) -> bool {
        self.id == (event as &dyn Any).type_id()
    }

    /// The [`Event::name`] of its events.
    pub fn name(self) -> &'static str {
        (self.name)()
    }
}

/// What an edition does when something happens, in a file of its own.
pub trait Listener: Send + Sync {
    /// PHP's `getName()`.
    fn name(&self) -> &'static str;

    /// The events it handles (PHP: `getEvents()`): `const { &[event::<SessionCreated>()] }`.
    fn events(&self) -> &'static [EventType];

    /// Whether it runs in shadow mode ([`crate::shadow`]). Only for a listener whose every
    /// effect is one shadow mode already refuses or records, as a write to a database or a job
    /// for a queue is.
    fn shadow(&self) -> bool {
        false
    }

    /// Handles one of its [`Listener::events`]. It opens what it needs here, so that a
    /// dependency that fails is its own failure. It returns the error of a job it could not
    /// publish: [`Context::enqueue`] would hide it.
    fn handle<'a>(&'a self, context: &'a mut Context, event: &'a dyn Event) -> BoxFuture<'a, Result<()>>;
}

/// CE's listeners, in the order of `app/listeners.php`.
pub fn listeners() -> Vec<Box<dyn Listener>> {
    vec![Box::new(listeners::Log), Box::new(listeners::Mails), Box::new(listeners::Usage)]
}

/// The listeners of a process, in the order they run.
pub struct Bus(Vec<Box<dyn Listener>>);

impl Bus {
    pub fn new(listeners: Vec<Box<dyn Listener>>) -> Self {
        Self(listeners)
    }

    /// Runs the listeners of `event` in order and waits for each. A failure is recorded and the
    /// next listener still runs. PHP resolves a listener's dependencies outside its `try`, so a
    /// failure there reaches the route: not copied.
    pub async fn dispatch(&self, context: &mut Context, event: &dyn Event) {
        let shadow = context.state.is_shadow();
        for listener in &self.0 {
            let listens = listener.events().iter().any(|kind| kind.is(event));
            if !listens || (shadow && !listener.shadow()) {
                continue;
            }
            let name = listener.name();
            Span::add(&format!("listener.{name}.event"), event.name());
            let outcome = listener.handle(context, event).await;
            Span::add(&format!("listener.{name}.success"), outcome.is_ok());
            if let Err(error) = outcome {
                // The error's type, not its message, which can hold a customer's values.
                let message = error.kind.description();
                Span::add(&format!("listener.{name}.error.code"), i64::from(error.code));
                Span::add(&format!("listener.{name}.error.message"), message);
                Span::add(&format!("listener.{name}.error.file"), error.location.file());
                Span::add(&format!("listener.{name}.error.line"), i64::from(error.location.line()));
                tracing::warn!(
                    listener = name,
                    event = event.name(),
                    kind = error.kind.name(),
                    location = %error.location,
                    "listener failed: {message}"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// PHP's listeners and the events of each that Rust does not handle: PHP still serves the
    /// route that cancels an execution, and the usage hook sends a request's usage itself.
    const UNPORTED: [(&str, &str); 2] =
        [("executionCancelledCleanup", "ExecutionCancelled"), ("usage", "RequestCompleted")];

    /// PHP's events with no Rust type yet.
    const UNTYPED: [&str; 2] = ["ExecutionCancelled", "RequestCompleted"];

    /// The type exists, no route dispatches it yet: one that deletes a rule must,
    /// with a test, before Rust serves it.
    const UNDISPATCHED: [EventType; 1] = [event::<events::RuleDeleted>()];

    fn php(path: &str) -> String {
        let path = format!("{}/../../../{path}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    /// Each text of `source` between `start` and the next `end`.
    fn between<'a>(source: &'a str, start: &str, end: &str) -> Vec<&'a str> {
        source.split(start).skip(1).map(|rest| rest.split(end).next().unwrap().trim()).collect()
    }

    /// The listeners of `app/listeners.php` in order, each with its events.
    fn php_listeners() -> Vec<(String, String)> {
        let mut listeners = Vec::new();
        for class in between(&php("app/listeners.php"), "new ", "()") {
            let source = php(&format!("src/Appwrite/Bus/Listeners/{class}.php"));
            let name = between(&source, "function getName()", "}")[0].split('\'').nth(1).unwrap().to_owned();
            let events = between(&source, "function getEvents()", "}")[0];
            let events = between(events, "[", "]")[0].split(',').map(str::trim).filter(|event| !event.is_empty());
            for event in events {
                listeners.push((name.clone(), event.strip_suffix("::class").unwrap().to_owned()));
            }
        }
        listeners
    }

    #[test]
    fn the_listeners_are_php_s_in_its_order_but_for_the_unported() {
        let php = php_listeners();
        assert!(!php.is_empty(), "no listener was read");
        for (name, event) in UNPORTED {
            assert!(php.contains(&(name.to_owned(), event.to_owned())), "PHP has no {name} of {event}");
        }
        let expected: Vec<(String, String)> =
            php.into_iter().filter(|(name, event)| !UNPORTED.contains(&(name.as_str(), event.as_str()))).collect();
        let mut listed = Vec::new();
        for listener in listeners() {
            for event in listener.events() {
                listed.push((listener.name().to_owned(), event.name().to_owned()));
            }
        }
        assert_eq!(listed, expected);
    }

    #[test]
    fn the_events_are_php_s_but_for_the_untyped() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../src/Appwrite/Bus/Events");
        let php: BTreeSet<String> = std::fs::read_dir(directory)
            .unwrap()
            .map(|file| file.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        let dispatched = [
            event::<events::EmailVerified>(),
            event::<events::ExecutionCompleted>(),
            event::<events::ExecutionScheduled>(),
            event::<events::RuleCreated>(),
            event::<events::RuleUpdated>(),
            event::<events::SessionCreated>(),
        ];
        let typed = dispatched.into_iter().chain(UNDISPATCHED).map(EventType::name);
        let known: BTreeSet<String> = typed.chain(UNTYPED).map(str::to_owned).collect();
        assert_eq!(php, known);
    }
}
