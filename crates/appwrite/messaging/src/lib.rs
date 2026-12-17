//! The Messaging service (`src/Appwrite/Platform/Modules/Messaging`).
//!
//! Its reads of stored documents: the providers and a provider, the topics and a topic, a
//! topic's subscribers and a subscriber, the messages, a message and a message's targets. Every
//! route keeps the PHP contract: path, parameters and validators (in declaration order), groups,
//! scopes, labels, status codes, errors and response models.
//!
//! The writes, which create, schedule and send messages, stay on PHP.

use appwrite_core::platform::{Group, Labels, Module, Route};
use utopia_http::Method;

/// The Messaging module.
pub struct Messaging;

const GROUPS: &[Group] = &[Group::Api, Group::Messaging];
const PROVIDERS_READ: &[&str] = &["providers.read"];
const TOPICS_READ: &[&str] = &["topics.read"];
const SUBSCRIBERS_READ: &[&str] = &["subscribers.read"];
const MESSAGES_READ: &[&str] = &["messages.read"];

/// A Messaging route: `METHOD "path"`, then its labels by name (`resource`: `resourceType`). No
/// Messaging read has an alias, an event, an audit, a usage resource or an abuse limit.
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        scopes: $scopes:expr,
        resource: $resource:literal,
        summary: $summary:literal,
        description: $description:literal,
        group: $group:literal,
        params: $params:ident,
        responses: $responses:expr,
        serve: $serve:ident $(($handler:path))?
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: "messaging",
            name: $name,
            sdk: $name,
            scopes: $scopes,
            groups: $crate::GROUPS,
            labels: $crate::Labels { resource_type: Some($resource), ..$crate::Labels::NONE },
            summary: $summary,
            description: $description,
            group: $group,
            auth: &["Admin", "Key"],
            params: $params,
            responses: $responses,
            serve: $serve $(($handler))?,
        }
    };
}

mod http;
mod model;

impl Module for Messaging {
    fn name(&self) -> &'static str {
        "messaging"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Modules/Messaging/Services/Http.php`: the reads, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Messaging.routes();
        let routes: Vec<(&str, &str, &str, &str)> = routes
            .iter()
            .map(|route| (route.method().as_str(), route.path(), route.name(), route.sdk_method()))
            .collect();
        let expected = [
            ("GET", "/v1/messaging/providers", "listProviders", "listProviders"),
            ("GET", "/v1/messaging/providers/:providerId", "getProvider", "getProvider"),
            ("GET", "/v1/messaging/topics", "listTopics", "listTopics"),
            ("GET", "/v1/messaging/topics/:topicId", "getTopic", "getTopic"),
            ("GET", "/v1/messaging/topics/:topicId/subscribers", "listSubscribers", "listSubscribers"),
            ("GET", "/v1/messaging/topics/:topicId/subscribers/:subscriberId", "getSubscriber", "getSubscriber"),
            ("GET", "/v1/messaging/messages", "listMessages", "listMessages"),
            ("GET", "/v1/messaging/messages/:messageId/targets", "listTargets", "listTargets"),
            ("GET", "/v1/messaging/messages/:messageId", "getMessage", "getMessage"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` and `messaging` groups and names no event, audit, alias,
    /// usage resource, cache or abuse limit.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Messaging.routes() {
            assert_eq!(route.groups(), [Group::Api, Group::Messaging], "{}", route.path());
            assert_eq!(route.namespace(), "messaging", "{}", route.path());
            assert!(route.event().is_none() && route.audit().is_none(), "{}", route.path());
            assert!(route.aliases().is_empty() && route.labels().usage_resource.is_empty(), "{}", route.path());
            assert!(
                !route.labels().dry_run && !route.labels().cache && route.labels().abuse.is_empty(),
                "{}",
                route.path()
            );
        }
    }
}
