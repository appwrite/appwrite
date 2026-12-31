//! The Messaging service (`src/Appwrite/Platform/Modules/Messaging`).
//!
//! Every route keeps the PHP contract: path, parameters and validators (in declaration order),
//! groups, scopes, labels, status codes, errors and response models.

use appwrite_core::platform::{Group, Labels, Module, Route};
use utopia_http::Method;

/// The Messaging module.
pub struct Messaging;

const GROUPS: &[Group] = &[Group::Api, Group::Messaging];
const PROVIDERS_WRITE: &[&str] = &["providers.write"];
const PROVIDERS_READ: &[&str] = &["providers.read"];
const TOPICS_WRITE: &[&str] = &["topics.write"];
const SUBSCRIBERS_WRITE: &[&str] = &["subscribers.write"];
const TOPICS_READ: &[&str] = &["topics.read"];
const SUBSCRIBERS_READ: &[&str] = &["subscribers.read"];
const MESSAGES_WRITE: &[&str] = &["messages.write"];
const MESSAGES_READ: &[&str] = &["messages.read"];

/// A Messaging route: `METHOD "path"`, then its labels by name (`resource`: `resourceType`). No
/// Messaging read has an alias, an event, an audit, a usage resource or an abuse limit.
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        scopes: $scopes:expr,
        $(event: $event:literal, audit: ($audit:literal, $resource_id:literal),)?
        resource: $resource:literal,
        $(log_refusals: $log_refusals:literal,)?
        summary: $summary:literal,
        description: $description:literal,
        group: $group:literal,
        $(auth: $auth:expr,)?
        $(content_type: $content_type:literal,)?
        params: $params:ident,
        responses: $responses:expr,
        $(request_examples: $examples:expr,)?
        $(sdk_current: $current:literal, sdk_aliases: $aliases:expr,)?
        serve: $serve:ident $(($handler:path))?
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: "messaging",
            name: $name,
            sdk: $name,
            scopes: $scopes,
            $(event: Some($event),
            audit: Some(appwrite_core::platform::Audit { event: $audit, resource: $resource_id }),)?
            groups: $crate::GROUPS,
            labels: $crate::Labels {
                resource_type: Some($resource),
                $(log_refusals: $log_refusals,)?
                ..$crate::Labels::NONE
            },
            summary: $summary,
            description: $description,
            group: $group,
            auth: route!(@auth $($auth)?),
            $(content_type: $content_type,)?
            params: $params,
            responses: $responses,
            $(request_examples: $examples,)?
            $(sdk_current: $current, sdk_aliases: $aliases,)?
            serve: $serve $(($handler))?,
        }
    };
    (@auth) => { &["Admin", "Key"] };
    (@auth $auth:expr) => { $auth };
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

    /// `Modules/Messaging/Services/Http.php`: the routes in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Messaging.routes();
        let routes: Vec<(&str, &str, &str, &str)> = routes
            .iter()
            .map(|route| (route.method().as_str(), route.path(), route.name(), route.sdk_method()))
            .collect();
        let expected = [
            ("POST", "/v1/messaging/providers/mailgun", "createMailgunProvider", "createMailgunProvider"),
            ("PATCH", "/v1/messaging/providers/mailgun/:providerId", "updateMailgunProvider", "updateMailgunProvider"),
            ("POST", "/v1/messaging/providers/sendgrid", "createSendgridProvider", "createSendgridProvider"),
            (
                "PATCH",
                "/v1/messaging/providers/sendgrid/:providerId",
                "updateSendgridProvider",
                "updateSendgridProvider",
            ),
            ("POST", "/v1/messaging/providers/ses", "createSesProvider", "createSesProvider"),
            ("PATCH", "/v1/messaging/providers/ses/:providerId", "updateSesProvider", "updateSesProvider"),
            ("POST", "/v1/messaging/providers/resend", "createResendProvider", "createResendProvider"),
            ("PATCH", "/v1/messaging/providers/resend/:providerId", "updateResendProvider", "updateResendProvider"),
            ("POST", "/v1/messaging/providers/smtp", "createSmtpProvider", "createSmtpProvider"),
            ("PATCH", "/v1/messaging/providers/smtp/:providerId", "updateSmtpProvider", "updateSmtpProvider"),
            ("POST", "/v1/messaging/providers/bird-email", "createBirdEmailProvider", "createBirdEmailProvider"),
            (
                "PATCH",
                "/v1/messaging/providers/bird-email/:providerId",
                "updateBirdEmailProvider",
                "updateBirdEmailProvider",
            ),
            ("POST", "/v1/messaging/providers/msg91", "createMsg91Provider", "createMsg91Provider"),
            ("PATCH", "/v1/messaging/providers/msg91/:providerId", "updateMsg91Provider", "updateMsg91Provider"),
            ("POST", "/v1/messaging/providers/telesign", "createTelesignProvider", "createTelesignProvider"),
            (
                "PATCH",
                "/v1/messaging/providers/telesign/:providerId",
                "updateTelesignProvider",
                "updateTelesignProvider",
            ),
            ("POST", "/v1/messaging/providers/telnyx", "createTelnyxProvider", "createTelnyxProvider"),
            ("PATCH", "/v1/messaging/providers/telnyx/:providerId", "updateTelnyxProvider", "updateTelnyxProvider"),
            ("POST", "/v1/messaging/providers/textmagic", "createTextmagicProvider", "createTextmagicProvider"),
            (
                "PATCH",
                "/v1/messaging/providers/textmagic/:providerId",
                "updateTextmagicProvider",
                "updateTextmagicProvider",
            ),
            ("POST", "/v1/messaging/providers/twilio", "createTwilioProvider", "createTwilioProvider"),
            ("PATCH", "/v1/messaging/providers/twilio/:providerId", "updateTwilioProvider", "updateTwilioProvider"),
            ("POST", "/v1/messaging/providers/vonage", "createVonageProvider", "createVonageProvider"),
            ("PATCH", "/v1/messaging/providers/vonage/:providerId", "updateVonageProvider", "updateVonageProvider"),
            (
                "POST",
                "/v1/messaging/providers/vonage-messages",
                "createVonageMessagesProvider",
                "createVonageMessagesProvider",
            ),
            (
                "PATCH",
                "/v1/messaging/providers/vonage-messages/:providerId",
                "updateVonageMessagesProvider",
                "updateVonageMessagesProvider",
            ),
            ("POST", "/v1/messaging/providers/bird-sms", "createBirdSMSProvider", "createBirdSMSProvider"),
            ("PATCH", "/v1/messaging/providers/bird-sms/:providerId", "updateBirdSMSProvider", "updateBirdSMSProvider"),
            ("POST", "/v1/messaging/providers/fcm", "createFcmProvider", "createFcmProvider"),
            ("PATCH", "/v1/messaging/providers/fcm/:providerId", "updateFcmProvider", "updateFcmProvider"),
            ("POST", "/v1/messaging/providers/apns", "createApnsProvider", "createApnsProvider"),
            ("PATCH", "/v1/messaging/providers/apns/:providerId", "updateApnsProvider", "updateApnsProvider"),
            ("POST", "/v1/messaging/providers/appwrite", "createAppwriteProvider", "createAppwriteProvider"),
            (
                "PATCH",
                "/v1/messaging/providers/appwrite/:providerId",
                "updateAppwriteProvider",
                "updateAppwriteProvider",
            ),
            ("GET", "/v1/messaging/providers", "listProviders", "listProviders"),
            ("GET", "/v1/messaging/providers/:providerId", "getProvider", "getProvider"),
            ("DELETE", "/v1/messaging/providers/:providerId", "deleteProvider", "deleteProvider"),
            ("POST", "/v1/messaging/topics", "createTopic", "createTopic"),
            ("GET", "/v1/messaging/topics", "listTopics", "listTopics"),
            ("GET", "/v1/messaging/topics/:topicId", "getTopic", "getTopic"),
            ("PATCH", "/v1/messaging/topics/:topicId", "updateTopic", "updateTopic"),
            ("DELETE", "/v1/messaging/topics/:topicId", "deleteTopic", "deleteTopic"),
            ("POST", "/v1/messaging/topics/:topicId/subscribers", "createSubscriber", "createSubscriber"),
            ("GET", "/v1/messaging/topics/:topicId/subscribers", "listSubscribers", "listSubscribers"),
            ("GET", "/v1/messaging/topics/:topicId/subscribers/:subscriberId", "getSubscriber", "getSubscriber"),
            (
                "DELETE",
                "/v1/messaging/topics/:topicId/subscribers/:subscriberId",
                "deleteSubscriber",
                "deleteSubscriber",
            ),
            ("POST", "/v1/messaging/messages/email", "createEmail", "createEmail"),
            ("POST", "/v1/messaging/messages/sms", "createSMS", "createSMS"),
            ("POST", "/v1/messaging/messages/push", "createPush", "createPush"),
            ("GET", "/v1/messaging/messages", "listMessages", "listMessages"),
            ("GET", "/v1/messaging/messages/:messageId/targets", "listTargets", "listTargets"),
            ("GET", "/v1/messaging/messages/:messageId", "getMessage", "getMessage"),
            ("PATCH", "/v1/messaging/messages/email/:messageId", "updateEmail", "updateEmail"),
            ("PATCH", "/v1/messaging/messages/sms/:messageId", "updateSMS", "updateSMS"),
            ("PATCH", "/v1/messaging/messages/push/:messageId", "updatePush", "updatePush"),
            ("DELETE", "/v1/messaging/messages/:messageId", "delete", "delete"),
        ];
        assert_eq!(routes, expected);
    }

    /// Only writes have an event and an audit.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Messaging.routes() {
            assert_eq!(route.groups(), [Group::Api, Group::Messaging], "{}", route.path());
            assert_eq!(route.namespace(), "messaging", "{}", route.path());
            if *route.method() == Method::GET {
                assert!(route.event().is_none() && route.audit().is_none(), "{}", route.path());
            } else {
                let scope = match route.labels().resource_type {
                    Some("providers") => PROVIDERS_WRITE,
                    Some("messages") => MESSAGES_WRITE,
                    Some("topics") => TOPICS_WRITE,
                    Some("subscribers") => SUBSCRIBERS_WRITE,
                    _ => panic!("missing write resource for {}", route.name()),
                };
                assert_eq!(route.scopes(), scope);
                assert!(route.event().is_some() && route.audit().is_some());
            }
            assert!(route.aliases().is_empty() && route.labels().usage_resource.is_empty(), "{}", route.path());
            assert!(
                !route.labels().dry_run && !route.labels().cache && route.labels().abuse.is_empty(),
                "{}",
                route.path()
            );
        }
    }
}
