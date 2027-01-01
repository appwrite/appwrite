//! Per-request context handed to actions.

use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use bytes::Bytes;
use http::StatusCode;
use php_std::json::Flags;
use php_std::value as php;
use serde::Serialize;
use serde_json::Value;
use utopia_database::{Authorization, Database, Query};
use utopia_http::{Request, Response, TrustedHeaders, coerce};
use utopia_validators::object::Validator;

use super::hooks::resources::database_listeners::{self, Listened, UsageMetric};
use super::hooks::resources::hostnames;
use super::{Route, State};
use crate::auth::{ApiKey, roles};
use crate::database::collections::Schema;
use crate::database::documents::{Device, Session, User};
use crate::database::list_cache::ListCache;
use crate::database::{Databases, Project};
use crate::geo::Geo;
use crate::response::{Render, Version};
use crate::{Error, Result};

/// `Presences\State::COLLECTION_ID`.
const PRESENCES: &str = "presenceLogs";

/// `default` or `admin` (`X-Appwrite-Mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Default,
    Admin,
}

impl Mode {
    /// The mode as `X-Appwrite-Mode` names it.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Default => "default",
            Mode::Admin => "admin",
        }
    }
}

/// The session store a request carries (`Utopia\Auth\Store` as the `user`
/// resource decodes it from the cookie, `X-Appwrite-Session` or
/// `X-Fallback-Cookies`).
#[derive(Debug, Clone, Default)]
pub struct Store {
    /// The session cookie's name ([`ProjectNames::session`](super::ProjectNames::session)): the
    /// served project's, the console's in admin mode.
    pub key: String,
    pub id: String,
    pub secret: String,
}

/// Event state filled by actions (`$queueForEvents`).
#[derive(Debug, Default)]
pub struct EventState {
    /// Events beyond the route's own, in order: one per document a transaction's commit wrote,
    /// each published as its own (`$queueForEvents` set and triggered once per document).
    pub batch: Vec<Emission>,
    /// The transaction whose commit wrote the batch, which is then published before the answer, as an
    /// action that triggers its own events does, rather than with the shutdown's.
    pub batch_transaction: Option<String>,
    /// `setEvent()`: replaces the route's event pattern (empty after
    /// `reset()`: no event).
    pub event: Option<String>,
    pub params: Vec<(String, String)>,
    /// Explicit payload (`setPayload`); defaults to the response body.
    pub payload: Option<Bytes>,
    /// Extra delete messages to publish.
    pub deletes: Vec<Value>,
    /// Payload keys realtime leaves out (`setPayload($payload, sensitive: [...])`).
    pub sensitive: Vec<String>,
    /// The `database` and `collection` contexts of an event about a database's documents.
    pub database: Option<Box<crate::event::DatabaseContext>>,
    /// The `bucket` context of an event about a bucket's files (`setContext('bucket', $bucket)`).
    pub bucket: Option<Box<crate::event::BucketContext>>,
    /// The event's user, when the action sets one (`$queueForEvents->setUser()`,
    /// or `$user->setAttributes($profile)`): its message payload. `None` keeps
    /// the request's.
    pub actor: Option<Value>,
    /// Messages for other worker queues (`(queue, message)`: mails, SMS),
    /// published after the created users' events, as PHP's listeners send
    /// those before the action's own publishers.
    pub queued: Vec<(String, Value)>,
    /// The audit's resource as the action names it (`$auditContext->resource = ...`), for a
    /// route whose `audits.resource` label has none to render.
    pub audit_resource: Option<String>,
    /// Details of the route's audit (`$auditContext->setData()`).
    pub audit_data: AuditData,
    /// Other events the request audits next to its own (`$auditContext->addEvent()`).
    pub audit_events: Vec<AuditEvent>,
    /// The user whose session the action created, when its response has no body that names them:
    /// the project's session limit applies to them.
    pub session_user: Option<String>,
}

/// What an audit event may carry (`Appwrite\Event\Context\Audit::DATA_KEYS`): nothing else can
/// be queued, so no token or secret of the document a value is read from goes with it.
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct AuditData {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub method: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub provider: String,
    #[serde(rename = "providerEmail", skip_serializing_if = "String::is_empty")]
    pub provider_email: String,
    #[serde(rename = "linkedAt", skip_serializing_if = "String::is_empty")]
    pub linked_at: String,
}

/// An audit event of the request besides the route's own, with the same actor.
#[derive(Debug, Clone)]
pub struct AuditEvent {
    pub event: &'static str,
    pub resource: String,
    pub data: AuditData,
}

/// One event of a [`EventState::batch`]: what `setEvent()`, `setParam()`, `setPayload()` and the
/// database context set before a `trigger()`.
#[derive(Debug, Clone)]
pub struct Emission {
    pub event: String,
    pub params: Vec<(String, String)>,
    pub payload: Bytes,
    pub sensitive: Vec<String>,
    pub database: Option<Box<crate::event::DatabaseContext>>,
    pub bucket: Option<Box<crate::event::BucketContext>>,
}

/// Request context.
pub struct Context {
    pub state: Arc<State>,
    pub request: Request,
    pub route: Arc<Route>,
    pub path_params: Vec<(String, Value)>,

    pub project: Arc<Project>,
    pub project_found: bool,
    pub mode: Mode,
    pub locale: String,
    pub format: Option<Version>,

    /// Authenticated user (session or JWT), `None` for guests and keys.
    pub user: Option<User>,
    /// Current session of `user`.
    pub session: Option<Session>,
    /// Impersonated user (roles come from this user when set).
    pub target_user: Option<User>,
    pub key: Option<ApiKey>,
    /// `$response->setHideCredentials(true)`: the impersonator's discovery
    /// grant authorises the read.
    pub hide_credentials: bool,
    pub role: String,
    pub roles: Vec<String>,
    pub scopes: Vec<String>,
    /// The request's roles and whether document permissions are checked
    /// (`$authorization`), shared by its databases.
    pub authorization: Arc<Authorization>,

    pub ip: String,
    pub hostname: String,
    pub events: EventState,
    /// What the project database's listeners recorded, and the usage
    /// metrics actions add, in the order they happened.
    pub listened: Arc<Mutex<Listened>>,
    pub response_headers: Vec<(&'static str, String)>,
    /// Cookies every answer carries, the one of a failed request too.
    pub response_cookies: Vec<utopia_http::Cookie>,
    /// Whether the security headers (`Server`, `X-Content-Type-Options`,
    /// HSTS) apply. PHP's `general.php` adds them after it resolved the
    /// project, the mode and the API key; an error before that is sent
    /// without them.
    pub secured: bool,
    /// The domain of the custom domain rule the request comes from, when it
    /// serves the project (the `rule` resource).
    pub rule: Option<hostnames::Rule>,
    /// The error page the error thrown renders whatever the route and client (`view:` of
    /// `general.php`'s router refusals), with its calls to action.
    pub(in crate::platform) error_view: Option<Vec<super::hooks::error::Cta>>,
    /// What the abuse limits are kept per (`Limit::values()`), for the
    /// release of the failure limits after the action.
    pub abuse_params: Vec<(String, String)>,
    /// The keys of the account API key's user (see the `user` resource).
    pub account_keys: Vec<crate::database::project::Key>,
    /// The action answered and then failed (PHP sends a redirect, then
    /// throws): the error hook runs instead of the shutdown hooks.
    pub failed: bool,
    /// Whether the action started something that cannot be undone ([`Context::commit`]).
    committed: bool,
    /// The session store the request carries (`$store`): its key
    /// (the session cookie's name) and the decoded `id` and `secret`.
    pub store: Store,
    /// The response an init hook already sent (PHP's `$response->send()`
    /// before the action, `isSent()` after): the action is skipped, and an
    /// error a later hook throws is not sent.
    pub sent: Option<Response>,
    /// The file a `token` query parameter grants (`resourceToken`).
    pub resource_token: Option<super::ResourceToken>,
    pub usage_path: Option<String>,
    /// Whether the security headers were set when [`Context::send`] sent.
    pub sent_secured: bool,
    /// What an edition's hooks resolve for the request and read again later (Cloud's team and
    /// plan), by type.
    pub extensions: http::Extensions,
    /// The `geo` resource when an edition resolves the request's IPs elsewhere than the
    /// state's (Cloud's premium geo database); `None` is the state's. See [`Context::geo`].
    pub geo: Option<Arc<Geo>>,
    db: Option<Database>,
    platform_db: OnceLock<Database>,
    /// The `authDevice` resource once resolved: PHP resolves a resource once per request, so
    /// the session guard and the action see the same device even when a concurrent sign-in
    /// rotates its secret in between.
    auth_device: Option<Box<Option<Device>>>,
}

impl Context {
    /// `$request->getNegotiatedParams()`: the route's `cache.negotiate`
    /// params set to `auto`, resolved from the `Accept` header (empty when
    /// the client accepts none of their types).
    pub fn negotiated_params(&self) -> Vec<(String, String)> {
        if self.route.labels().cache_negotiate.is_empty() {
            return Vec::new();
        }
        crate::platform::hooks::shutdown::cache_write::negotiated(
            self.request.params(),
            self.route.labels().cache_negotiate,
            &self.request.header_line_or("accept", ""),
        )
    }

    pub(crate) fn new(
        state: Arc<State>,
        request: Request,
        route: Arc<Route>,
        path_params: Vec<(String, String)>,
    ) -> Self {
        let console = state.projects.console();
        let ip = crate::network::client_ip(
            request.remote_addr().unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)),
            request.headers(),
            &state.config.trusted_headers,
            &state.config.trusted_proxies,
        );
        let request = trusting(request, &state.config.trusted_proxies);
        let hostname = request.hostname();
        let locale = state.config.locale.clone();
        Self {
            path_params: path_params.into_iter().map(|(k, v)| (k, Value::String(v))).collect(),
            state,
            request,
            route,
            project: console,
            project_found: true,
            secured: false,
            rule: None,
            error_view: None,
            abuse_params: Vec::new(),
            account_keys: Vec::new(),
            failed: false,
            committed: false,
            store: Store::default(),
            sent: None,
            resource_token: None,
            usage_path: None,
            sent_secured: false,
            extensions: http::Extensions::new(),
            geo: None,
            mode: Mode::Default,
            locale,
            format: None,
            user: None,
            session: None,
            target_user: None,
            key: None,
            hide_credentials: false,
            role: roles::GUESTS.to_owned(),
            roles: vec!["any".to_owned()],
            scopes: Vec::new(),
            authorization: Arc::new(Authorization::new(true)),
            ip,
            hostname,
            events: EventState::default(),
            listened: Arc::default(),
            response_headers: Vec::new(),
            response_cookies: Vec::new(),
            db: None,
            platform_db: OnceLock::new(),
            auth_device: None,
        }
    }

    /// The request's correlation ID (`X-Request-Id`, [`crate::request_id`]): empty only for a
    /// request that did not come through the platform's service.
    pub fn request_id(&self) -> &str {
        self.request.header(crate::request_id::HEADER).unwrap_or_default()
    }

    /// Keeps the request from PHP from here on ([`crate::fallback`]): what it declines after this
    /// is an error. An action calls it just before work PHP would do a second time if it served the
    /// request too, such as publishing a job that runs a function. The publish itself may fail
    /// without saying whether the job was taken, so it counts as started.
    pub fn commit(&mut self) {
        self.committed = true;
        self.response_headers.retain(|(name, _)| *name != crate::unported::HEADER);
    }

    /// Whether [`Context::commit`] was called.
    pub(crate) fn committed(&self) -> bool {
        self.committed
    }

    /// The value a trusted proxy forwarded in `header` (`x-forwarded-host`,
    /// `x-forwarded-port`): its rightmost entry, or `None` when the request
    /// does not come from `_APP_TRUSTED_PROXIES` or the header is empty.
    pub fn forwarded(&self, header: &str) -> Option<String> {
        forwarded(&self.request, &self.state.config.trusted_proxies, header)
    }

    /// `dbForProject`.
    pub fn db(&mut self) -> Result<Database> {
        if let Some(db) = &self.db {
            return Ok(db.clone());
        }
        let db = self.state.request_database(&self.route, &self.project, self.authorization.clone())?;
        Databases::scope(&db, &self.scope());
        super::hooks::init::database_timeout::database_timeout(&self.state, &self.request, &db)?;
        // Project listeners belong only on project databases.
        if !self.project.is_console()
            && !self.project.id.is_empty()
            && !self.state.hooks.use_platform_database(&self.route, &self.project, &self.state.config.region)
        {
            database_listeners::listen(&db, &self.listened)?;
            let hooks = self.state.hooks.clone();
            hooks.database(self, &db)?;
        }
        self.db = Some(db.clone());
        Ok(db)
    }

    /// `getDatabasesDB($database)`: the database `database` (a `databases` document) keeps its
    /// collections in, as the edition opens it ([`super::Hooks::databases_db`]) or else
    /// server-ce ([`crate::database::Databases::tenant`]), with the development timeout header
    /// applied. `None` for a database on another server that the edition does not open.
    pub async fn databases_db(&mut self, database: &utopia_database::Document) -> Result<Option<Database>> {
        let hooks = self.state.hooks.clone();
        let db = match hooks.databases_db(self, database).await? {
            Some(db) => db,
            None => {
                let dsn = database.get("database").map(utopia_database::value::to_text).unwrap_or_default();
                let databases = &self.state.databases;
                match databases.tenant(&dsn, &self.project, self.authorization.clone())? {
                    Some(db) => db,
                    None => match databases.product(&dsn, &self.project, self.authorization.clone()).await? {
                        Some(db) => db,
                        None => return Ok(None),
                    },
                }
            }
        };
        Databases::scope(&db, &self.scope());
        super::hooks::init::database_timeout::database_timeout(&self.state, &self.request, &db)?;
        Ok(Some(db))
    }

    /// The `authDevice` resource: the account switching device the request
    /// carries, when it verifies. Resolved on first use and kept for the request.
    pub async fn auth_device(&mut self) -> Result<Option<Device>> {
        if let Some(device) = &self.auth_device {
            return Ok(device.as_ref().clone());
        }
        let device = super::hooks::resources::auth_device::resolve(self).await?;
        self.auth_device = Some(Box::new(device.clone()));
        Ok(device)
    }

    /// The `geo` resource: where the request looks IPs up.
    /// The lifecycle schedule loaded when the API started.
    pub fn runtime_stages(&self) -> &crate::runtimes::Stages {
        &self.state.runtime_stages
    }

    pub fn geo(&self) -> &Geo {
        self.geo.as_deref().unwrap_or(&self.state.geo)
    }

    pub fn alert_registry(&self) -> super::AlertRegistry {
        self.state.hooks.alert_registry()
    }

    /// `dbForPlatform`.
    pub fn platform_db(&self) -> Result<Database> {
        if let Some(db) = self.platform_db.get() {
            return Ok(db.clone());
        }
        let db = self.state.databases.platform(self.authorization.clone())?;
        Databases::scope(&db, &self.scope());
        Ok(self.platform_db.get_or_init(|| db).clone())
    }

    /// `getProjectDB($project)`: the database of a project the request names itself, rather than
    /// the one it acts in ([`Context::db`]).
    pub fn project_db(&self, project: &Project) -> Result<Database> {
        let db = self.state.databases.project(project, self.authorization.clone())?;
        Databases::scope(&db, &self.scope());
        Ok(db)
    }

    /// The `scope` of the databases opened for this request, `api.<method>.<uri>`, as PHP's
    /// `dbForProject` sets it ([`Databases::scope`]).
    pub(crate) fn scope(&self) -> String {
        format!("api.{}.{}", self.request.method(), self.request.uri())
    }

    /// The request's response format, if it is older than the server's. A `before_auth` check runs
    /// before [`Self::render`] knows it.
    pub fn older_format(&self) -> Option<Version> {
        super::hooks::init::request::older_format(self)
    }

    /// Whether sensitive fields are visible (API keys and privileged users).
    pub fn render(&self) -> Render {
        Render {
            sensitive: self.is_key() || self.is_privileged(),
            hide_credentials: self.hide_credentials || self.target_user.is_some(),
            format: self.format,
        }
    }

    pub fn is_key(&self) -> bool {
        roles::is_key(&self.roles)
    }

    /// `User::isPrivileged`: CE's privileged roles and those the edition adds.
    pub fn is_privileged(&self) -> bool {
        roles::is_privileged(&self.roles) || self.roles.iter().any(|role| self.state.hooks.privileged_role(role))
    }

    /// The credential the request resolved to, for the access log: its key (an account key
    /// included, which also names a user), else the credential that resolved its user, else
    /// none. A user an edition's credential resolved is `bearer` when the edition says a bearer
    /// credential authenticates the request, `other` otherwise. The user it acts as is the
    /// impersonated one while impersonating, with its impersonator, as audits record them.
    pub fn authenticated(&self) -> crate::telemetry::Authenticated {
        use crate::telemetry::{Authenticated, UserCredential};
        let user = self.roles_user().map(|user| user.id.clone()).unwrap_or_default();
        let impersonator = self.target_user.as_ref().and(self.user.as_ref()).map(|user| user.id.clone());
        if let Some(key) = &self.key {
            return Authenticated {
                scheme: "key",
                key_type: Some(key.kind.name()),
                key_id: key.stored.as_ref().map(|stored| stored.id.clone()),
                user,
                impersonator,
            };
        }
        let scheme = match (&self.user, self.extensions.get::<UserCredential>()) {
            (None, _) => "none",
            (Some(_), Some(credential)) => credential.0,
            (Some(_), None) if self.state.hooks.bearer(self) => "bearer",
            (Some(_), None) => "other",
        };
        Authenticated { scheme, key_type: None, key_id: None, user, impersonator }
    }

    /// The user whose roles apply (impersonated target or the session user).
    pub fn roles_user(&self) -> Option<&User> {
        self.target_user.as_ref().or(self.user.as_ref())
    }

    /// Raw parameter: path params override request params.
    pub fn param(&self, key: &str) -> Option<&Value> {
        if let Some((_, v)) = self.path_params.iter().find(|(k, _)| *k == key) {
            return Some(v);
        }
        self.request.params().get(key)
    }

    /// A required parameter (`Param "x" is not optional.` when missing).
    pub fn required(&self, key: &str, validator: &dyn Validator) -> Result<Value> {
        let Some(value) = self.param(key) else {
            return Err(Error::missing_param(key));
        };
        validator.check(value).map_err(|d| Error::invalid_param(key, &d))?;
        Ok(coerce(value, validator))
    }

    /// An optional parameter with Utopia semantics: missing → default (not
    /// validated); explicit `null` with a non-null default → default.
    pub fn optional(&self, key: &str, default: Value, validator: &dyn Validator) -> Result<Value> {
        let Some(value) = self.param(key) else {
            return Ok(default);
        };
        if value.is_null() {
            if !default.is_null() && !validator.accepts_null() {
                return Ok(default);
            }
            return Ok(Value::Null);
        }
        validator.check(value).map_err(|d| Error::invalid_param(key, &d))?;
        Ok(coerce(value, validator))
    }

    /// Required string parameter (PHP string cast).
    pub fn required_str(&self, key: &str, validator: &dyn Validator) -> Result<String> {
        Ok(php::to_string(&self.required(key, validator)?).unwrap_or_default())
    }

    /// Optional string parameter (PHP string cast; `None` for null).
    pub fn optional_str(&self, key: &str, default: &str, validator: &dyn Validator) -> Result<Option<String>> {
        let v = self.optional(key, Value::String(default.to_owned()), validator)?;
        Ok(if v.is_null() { None } else { php::to_string(&v) })
    }

    /// The `queries` parameter validated by `schema`'s `Queries` validator,
    /// then parsed (`Query::parseQueries`).
    pub fn queries(&self, schema: &Schema) -> Result<Vec<Query>> {
        self.queries_validated(&schema.validator())
    }

    /// The `queries` parameter validated by `validator` (a `Queries` validator), then parsed
    /// (`Query::parseQueries`).
    pub fn queries_validated(
        &self,
        validator: &utopia_database::validator::queries::base::Queries,
    ) -> Result<Vec<Query>> {
        self.named_queries("queries", validator)
    }

    pub(super) fn named_queries(
        &self,
        name: &str,
        validator: &utopia_database::validator::queries::base::Queries,
    ) -> Result<Vec<Query>> {
        self.aliased_queries(name, validator, &[])
    }

    /// [`Self::named_queries`] for a list whose `aliases` name stored attributes. PHP validates
    /// the text with every quoted alias replaced, then renames only the attribute each query
    /// names itself, not those nested in it.
    pub(super) fn aliased_queries(
        &self,
        name: &str,
        validator: &utopia_database::validator::queries::base::Queries,
        aliases: &[(&str, &str)],
    ) -> Result<Vec<Query>> {
        let Some(value) = self.param(name) else {
            return Ok(Vec::new());
        };
        if value.is_null() {
            return Ok(Vec::new());
        }
        let mut stored = value.clone();
        for query in stored.as_array_mut().into_iter().flatten() {
            if let Value::String(text) = query {
                for (alias, attribute) in aliases {
                    *text = text.replace(&format!("\"{alias}\""), &format!("\"{attribute}\""));
                }
            }
        }
        let value = utopia_database::Value::from_json(value);
        if !validator.is_valid(&utopia_database::Value::from_json(&stored)) {
            return Err(Error::invalid_param(name, &validator.description()));
        }
        let utopia_database::Value::Array(items) = value else {
            return Ok(Vec::new());
        };
        items
            .values()
            .map(|q| {
                let mut query = Query::parse(&utopia_database::value::to_text(q), false)
                    .map_err(|e| Error::with_message(crate::ErrorType::GeneralQueryInvalid, e.message().to_owned()))?;
                if let Some((_, attribute)) = aliases.iter().find(|(alias, _)| *alias == query.attribute()) {
                    query.set_attribute(*attribute);
                }
                Ok(query)
            })
            .collect()
    }

    /// Optional loose boolean parameter cast like PHP (`(bool)`).
    pub fn optional_bool(&self, key: &str, default: bool) -> Result<bool> {
        let v = self.optional(key, Value::Bool(default), &utopia_validators::object::Boolean::LOOSE)?;
        Ok(php::truthy(&v))
    }

    /// `$queueForEvents->setParam($key, $value)`.
    pub fn event_param(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        if let Some(p) = self.events.params.iter_mut().find(|(k, _)| k == key) {
            p.1 = value;
        } else {
            self.events.params.push((key.to_owned(), value));
        }
    }

    /// `$mqtt->revoke($projectId, $userId)`: asks the MQTT brokers to drop
    /// the user's connections. Failures are logged, as in PHP.
    pub async fn mqtt_revoke(&self, user_id: &str) {
        mqtt_revoke(&self.state, &self.project.id, user_id).await;
    }

    /// `$mqtt->revokeTopic($projectId, $userId, $topicId)`: asks the MQTT brokers to end the
    /// user's subscription to the topic. Failures are logged, as in PHP.
    pub async fn mqtt_unsubscribe(&self, user_id: &str, topic_id: &str) {
        let message = serde_json::json!({
            "action": "unsubscribe",
            "project": self.project.id,
            "userId": user_id,
            "topic": topic_id,
        });
        if let Err(e) = self.state.publish("mqtt", message.to_string().as_bytes()).await {
            tracing::error!(error = %e, "Failed to unsubscribe MQTT connection");
        }
    }

    /// `(clone $queueForRealtime)->reset()->setProject($project)
    /// ->setEvent('users.[userId].sessions.delete')->setParam('userId', $id)
    /// ->trigger()`: tells the user's realtime connections, now and with no
    /// payload, that their sessions are gone (an account just claimed).
    pub async fn realtime_sessions_deleted(&self, user_id: &str) {
        let pattern = "users.[userId].sessions.delete";
        let params = [("userId".to_owned(), user_id.to_owned())];
        let Ok(events) = crate::event::generate_events(pattern, &params) else { return };
        let Some(target) = crate::event::realtime_target(pattern, &params, None) else { return };
        let Ok(payload) = crate::event::Text::new("[]") else { return };
        let Some(message) = crate::event::realtime_message(&self.project.id, &target, Some(user_id), &events, &payload)
        else {
            return;
        };
        if let Err(e) = self.state.publish("realtime", &message).await {
            tracing::warn!(error = %e, "realtime publish failed");
        }
    }

    /// The same for the device that shows a QR token: what was decided, never by whom.
    pub async fn realtime_qr_token(&self, token_id: &str, status: &str) {
        let pattern = "qrTokens.[tokenId].update";
        let params = [("tokenId".to_owned(), token_id.to_owned())];
        let Ok(events) = crate::event::generate_events(pattern, &params) else { return };
        let Some(target) = crate::event::realtime_target(pattern, &params, None) else { return };
        let payload = serde_json::json!({"tokenId": token_id, "status": status});
        let Ok(payload) = serde_json::value::to_raw_value(&payload) else { return };
        let Some(message) = crate::event::realtime_message(&self.project.id, &target, None, &events, &payload) else {
            return;
        };
        if let Err(e) = self.state.publish("realtime", &message).await {
            tracing::warn!(error = %e, "realtime publish failed");
        }
    }

    /// Publishes a console user's own event to their realtime connections, now.
    pub async fn console_event<T: Serialize>(
        &self,
        pattern: &str,
        params: &[(String, String)],
        user_id: &str,
        payload: &T,
    ) {
        let Ok(events) = crate::event::generate_events(pattern, params) else { return };
        let Some(target) = crate::event::realtime_target(pattern, params, None) else { return };
        let Ok(payload) = serde_json::to_string(payload).and_then(|json| crate::event::Text::new(&json)) else {
            return;
        };
        let Some(message) = crate::event::realtime_message(
            crate::database::Project::CONSOLE,
            &target,
            Some(user_id),
            &events,
            &payload,
        ) else {
            return;
        };
        if let Err(e) = self.state.publish("realtime", &message).await {
            tracing::warn!(error = %e, "realtime publish failed");
        }
    }

    /// `PresenceState::deleteForUser()`: the presences of a user who can no
    /// longer be online (blocked or deleted) are deleted now, not at their
    /// `expiresAt`, and their subscribers told. The user is already blocked
    /// or deleted, so a failure is logged, not returned.
    pub async fn delete_presences(&mut self, user: &crate::database::documents::User) {
        let deleted = match self.delete_user_presences(user).await {
            Ok(deleted) => deleted,
            Err(e) => {
                tracing::warn!(error = %e, project = %self.project.id, user = %user.id, "presence cleanup failed");
                return;
            }
        };
        if deleted.is_empty() {
            return;
        }
        self.metric("users.presence", -(deleted.len() as i64));
        for mut presence in deleted {
            for attribute in ["$collection", "$tenant", "hostname", "permissionsHash", "userInternalId", "connections"]
            {
                presence.remove(attribute);
            }
            let pattern = "presences.[presenceId].delete";
            let params = [("presenceId".to_owned(), presence.id().to_owned())];
            let Ok(events) = crate::event::generate_events(pattern, &params) else { continue };
            let Some(mut target) = crate::event::realtime_target(pattern, &params, None) else {
                continue;
            };
            target.roles = presence.permissions_by_type("read").unwrap_or_default();
            let json = utopia_database::value::to_plain(&utopia_database::Value::from(presence)).to_json();
            let Ok(payload) = crate::event::Text::new(
                &php_std::json::to_string(&json, Flags::UNESCAPED_UNICODE).unwrap_or_else(|_| "{}".to_owned()),
            ) else {
                continue;
            };
            let Some(message) = crate::event::realtime_message(&self.project.id, &target, None, &events, &payload)
            else {
                continue;
            };
            if let Err(e) = self.state.publish("realtime", &message).await {
                tracing::warn!(error = %e, "realtime publish failed");
            }
        }
    }

    /// Deletes `user`'s presences (skipping authorization) and purges the
    /// presences list cache (a new version, as `ListCache::purge()`),
    /// returning the deleted documents.
    async fn delete_user_presences(
        &mut self,
        user: &crate::database::documents::User,
    ) -> Result<Vec<utopia_database::Document>> {
        let db = self.db()?;
        let mut deleted: Vec<utopia_database::Document> = Vec::new();
        let mut collect = |presence: utopia_database::Document| -> utopia_database::Result<()> {
            deleted.push(presence);
            Ok(())
        };
        db.authorization()
            .skip(db.delete_documents(
                PRESENCES,
                vec![utopia_database::Query::equal("userInternalId", [user.sequence.to_string()])],
                utopia_database::database::BATCH_SIZE,
                Some(&mut collect),
            ))
            .await?;
        if !deleted.is_empty() {
            ListCache::purge_after_write(&db, PRESENCES).await;
        }
        Ok(deleted)
    }

    /// `setPayload($response->output(...), sensitive: $keys)`: the payload,
    /// with the keys realtime leaves out.
    pub fn event_payload_sensitive<T: Serialize>(&mut self, payload: &T, sensitive: &[&'static str]) {
        self.event_payload(payload);
        self.events.sensitive = sensitive.iter().map(|key| (*key).to_owned()).collect();
    }

    /// `$queueForEvents->setPayload(...)`.
    /// `setPayload($response->output(...))`: rendered before the response
    /// format's filters, as PHP's `output()` renders it.
    pub fn event_payload<T: Serialize>(&mut self, payload: &T) {
        self.events.payload = Some(Bytes::from(crate::response::current(payload)));
    }

    /// Publishes a message to a queue the PHP workers consume, now (as the
    /// action's publishers do: `$publisherForMails->enqueue(...)`).
    pub async fn enqueue<T: Serialize>(&self, queue: &str, message: &T) {
        if let Err(e) = self.state.publisher.publish(queue, message).await {
            tracing::warn!(error = %e, queue, "queue publish failed");
        }
    }

    /// `$bus->dispatch(...)`: runs the listeners of `event` and waits for them. None can fail the
    /// request.
    pub async fn dispatch(&mut self, event: &dyn crate::bus::Event) {
        let bus = self.state.bus.clone();
        bus.dispatch(self, event).await;
    }

    /// Records a usage metric (database listener equivalent).
    pub fn metric(&mut self, key: &str, value: i64) {
        self.listened.lock().unwrap_or_else(|e| e.into_inner()).metrics.push(UsageMetric::new(key, value));
    }

    /// Records a usage metric counted against a resource of the project (`$usage->setResource($kind)
    /// ->setResourceId($id)->setResourceInternalId($internal_id)->addMetric($key, $value)`).
    pub fn resource_metric(&mut self, key: &str, value: i64, kind: &str, id: &str, internal_id: &str) {
        let metric = UsageMetric::of_resource(key, value, kind, id, internal_id);
        self.listened.lock().unwrap_or_else(|e| e.into_inner()).metrics.push(metric);
    }

    /// JSON response with PHP encoding.
    pub fn json<T: Serialize>(&self, status: StatusCode, model: &T) -> Response {
        Response::json_bytes(status, crate::response::encode(model).unwrap_or_else(|_| b"{}".to_vec()))
    }

    pub fn ok<T: Serialize>(&self, model: &T) -> Response {
        self.json(StatusCode::OK, model)
    }

    pub fn created<T: Serialize>(&self, model: &T) -> Response {
        self.json(StatusCode::CREATED, model)
    }

    /// Sends `response` from an init hook (`$response->send()`): with the
    /// headers added so far, and no action after it.
    pub fn send(&mut self, mut response: Response) {
        for (k, v) in &self.response_headers {
            response.add(k, v);
        }
        for cookie in &self.response_cookies {
            response.add_cookie(cookie.clone());
        }
        self.sent_secured = self.secured;
        self.sent = Some(response);
    }

    pub fn no_content(&self) -> Response {
        Response::no_content_response().with_default_content_type()
    }

    /// The `User-Agent` (with `X-Forwarded-User-Agent` for API keys).
    pub fn user_agent(&self, default: &str) -> String {
        user_agent(&self.request, self.is_key(), default)
    }

    /// [`Context::ip`] as an address. The text is the caller's address as its proxy wrote it,
    /// which is what PHP stores and keys limits by; compare addresses and ranges on this.
    pub fn ip_addr(&self) -> Option<std::net::IpAddr> {
        self.ip.parse().ok()
    }

    /// The IP of the end user the request is made for (`getClientIP()`):
    /// `X-Forwarded-IP` when an API key sends a valid address, else the
    /// caller's own IP. Use it for what is recorded about the user (sessions,
    /// tokens); rate limits and network rules stay on [`Context::ip`].
    pub fn client_ip(&self) -> String {
        if self.is_key()
            && let Some(forwarded) = forwarded_ip(&self.request)
        {
            return forwarded;
        }
        self.ip.clone()
    }

    /// Localised text.
    pub fn text(&self, key: &str, default: Option<&str>) -> String {
        self.state.translations.text(&self.locale, key, default)
    }

    /// A session's `countryName`: `countries.<code>`, or
    /// `locale.country.unknown`.
    pub fn country_name(&self, code: &str) -> String {
        let unknown = self.text("locale.country.unknown", None);
        self.text(&format!("countries.{}", code.to_lowercase()), Some(&unknown))
    }

    /// The `allowedHostnames` resource (CORS, origins and redirects).
    pub fn allowed_hostnames(&self) -> Vec<String> {
        hostnames::allowed_hostnames(
            &self.state,
            &self.project,
            self.project_found,
            &self.request,
            self.rule.as_ref(),
            self.mode == Mode::Admin,
        )
    }

    /// The `allowedSchemes` resource.
    pub fn allowed_schemes(&self) -> Vec<String> {
        hostnames::allowed_schemes(&self.state, &self.project, self.project_found, self.mode == Mode::Admin)
    }

    /// The `redirectValidator` resource: `url` must be on an allowed
    /// hostname or scheme. The error is the validator's description.
    pub fn validate_redirect(&self, url: &str) -> std::result::Result<(), String> {
        let hosts = self.allowed_hostnames();
        let schemes = self.allowed_schemes();
        crate::network::validate_redirect(url, &hosts, &schemes, self.state.config.force_https)
    }

    /// The plan limit for a single transaction, if one is configured.
    pub fn transaction_size_limit(&self) -> Option<i64> {
        self.state.hooks.plan(self)?.get("databasesTransactionSize")?.as_i64()
    }

    /// The most documents a bulk write takes or answers with.
    pub fn database_batch_limit(&self) -> i64 {
        let plan = self.state.hooks.plan(self);
        let limit = plan.as_ref().and_then(|plan| plan.get("databasesBatchSize")).and_then(Value::as_i64);
        limit.unwrap_or(self.state.config.database_batch)
    }

    /// Plan flags (`$plan`); empty in CE.
    pub fn plan_allows(&self, flag: &str) -> bool {
        if self.project.is_console() {
            return true;
        }
        match self.state.hooks.plan(self) {
            None => true,
            Some(plan) if plan.is_empty() => true,
            Some(plan) => plan.get(flag).map(php::truthy).unwrap_or(false),
        }
    }
}

/// The value the nearest trusted proxy wrote to a forwarded header (its
/// rightmost entry); `None` when the connection is not from a trusted proxy
/// or the header is missing or empty.
///
/// PHP: `Request::trustedValue()` over the `host` / `port` lists
/// `Appwrite\Utopia\Request` trusts only from `_APP_TRUSTED_PROXIES`.
fn forwarded(request: &Request, trusted_proxies: &[String], header: &str) -> Option<String> {
    if !crate::network::from_proxy(request.remote_addr(), trusted_proxies) {
        return None;
    }
    crate::network::forwarded(request.headers(), header)
}

/// The forwarded headers believed of a request a trusted proxy sent: its host and port, with
/// the scheme every request is believed for. The client's address is [`crate::network::client_ip`]'s.
static PROXIED: LazyLock<Arc<TrustedHeaders>> = LazyLock::new(|| {
    Arc::new(TrustedHeaders::new([""; 0], ["x-forwarded-proto"], ["x-forwarded-host"], ["x-forwarded-port"]))
});

/// The request, believing `X-Forwarded-Host` and `X-Forwarded-Port` when it comes from a trusted
/// proxy, so that [`Request::hostname`] and [`Request::port`] read what PHP's do
/// (`Appwrite\Utopia\Request::__construct`).
fn trusting(request: Request, trusted_proxies: &[String]) -> Request {
    if crate::network::from_proxy(request.remote_addr(), trusted_proxies) {
        request.with_trusted(PROXIED.clone())
    } else {
        request
    }
}

/// The request's hostname as [`Context::new`] reads it: `X-Forwarded-Host` believed from a
/// trusted proxy.
pub(in crate::platform) fn trusted_hostname(request: &Request, trusted_proxies: &[String]) -> String {
    if crate::network::from_proxy(request.remote_addr(), trusted_proxies) {
        trusting(request.clone(), trusted_proxies).hostname()
    } else {
        request.hostname()
    }
}

/// `Appwrite\Utopia\Request::getUserAgent()`: `X-Forwarded-User-Agent` for an API key that
/// sends one, else `User-Agent`, else `default`.
fn user_agent(request: &Request, key: bool, default: &str) -> String {
    if key && let Some(forwarded) = request.header_line("x-forwarded-user-agent").filter(|v| !v.is_empty() && v != "0")
    {
        return forwarded;
    }
    request.user_agent(default)
}

/// The address `X-Forwarded-IP` names, as written, when it is a valid one
/// (`Appwrite\Utopia\Request::getClientIP()`).
fn forwarded_ip(request: &Request) -> Option<String> {
    let line = request.header_line("x-forwarded-ip")?;
    let forwarded = line.trim_matches(crate::network::BLANKS);
    crate::network::valid_ip(forwarded).then(|| forwarded.to_owned())
}

/// `$mqtt->revoke($projectId, $userId)`, for hooks without a [`Context`].
pub(crate) async fn mqtt_revoke(state: &State, project_id: &str, user_id: &str) {
    let message = php_std::json::to_string(
        &serde_json::json!({
            "action": "revoke",
            "project": project_id,
            "userId": user_id,
        }),
        Flags::UNESCAPED_UNICODE,
    )
    .unwrap_or_else(|_| "{}".to_owned());
    if let Err(e) = state.publish("mqtt", message.as_bytes()).await {
        tracing::error!(error = %e, "Failed to revoke MQTT connections");
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;

    use super::*;

    /// A user's presences are deleted from the collection PHP keeps them in.
    #[test]
    fn presences_are_php_s_collection() {
        let php =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../src/Appwrite/Presences/State.php"))
                .unwrap();
        assert!(php.contains(&format!("public const COLLECTION_ID = '{PRESENCES}';")));
    }

    fn request(headers: &[(&str, &str)], remote: &str) -> Request {
        Request::new("GET", "/v1/health/version", headers.iter().copied(), Bytes::new()).with_remote(remote, None)
    }

    fn proxies() -> Vec<String> {
        vec!["10.0.0.0/8".to_owned()]
    }

    fn hostname(host: &str) -> String {
        trusting(request(&[("host", host)], "203.0.113.5"), &proxies()).hostname()
    }

    #[test]
    fn an_ordinary_host_is_unchanged() {
        for (host, expected) in [
            ("example.com:443", "example.com"),
            ("example.com", "example.com"),
            ("Example.COM:8080", "example.com"),
            ("localhost", "localhost"),
            ("127.0.0.1:80", "127.0.0.1"),
            ("[::1]", "[::1]"),
            ("[::1]:8080", "[::1]"),
            ("[2001:DB8::1]:443", "[2001:db8::1]"),
        ] {
            assert_eq!(hostname(host), expected, "{host}");
        }
    }

    /// `strtolower(strval(parse_url($protocol . '://' . $host, PHP_URL_HOST)))`
    /// (`packages/http/src/Adapter/Swoole/Request.php:143-148`); each value is what PHP 8.5 answers.
    #[test]
    fn the_host_is_read_as_parse_url_reads_it() {
        for (host, expected) in [
            ("x@admin.example.com", "admin.example.com"),
            ("user@localhost", "localhost"),
            ("user:secret@localhost:80", "localhost"),
            ("user:p@ss@host.com", "host.com"),
            ("@a.com", "a.com"),
            ("admin.example.com/x", "admin.example.com"),
            ("admin.example.com?x", "admin.example.com"),
            ("admin.example.com#x", "admin.example.com"),
            ("localhost?x", "localhost"),
            ("a.com/b@c.com", "a.com"),
            ("a.com?b@c.com", "a.com"),
            ("allowed.com:x@other.com", "other.com"),
            ("a.com:99999", ""),
            ("a.com:65536", ""),
            ("a.com:65535", "a.com"),
            ("a.com:", "a.com"),
            ("a.com:0", "a.com"),
            ("a.com:8a", "a.com"),
            ("a.com:80:90", "a.com:80"),
            (":80", ""),
            ("::1", ":"),
            ("", ""),
            ("a b.com", "a b.com"),
            ("a.com\\b", "a.com\\b"),
            ("a.com\tb", "a.com_b"),
            ("ÄB.com", "Äb.com"),
        ] {
            assert_eq!(hostname(host), expected, "{host:?}");
        }
    }

    /// A trusted proxy's `X-Forwarded-Host` (its rightmost entry) stands in for `Host`
    /// (`packages/http/src/Adapter/Swoole/Request.php:153-156`, `src/Appwrite/Utopia/Request.php:35-41`).
    #[test]
    fn a_forwarded_host_is_read_the_same_way() {
        let headers = [("host", "internal:8080"), ("x-forwarded-host", "spoofed.example, user@Example.com:8443/x")];
        assert_eq!(trusting(request(&headers, "10.0.0.1"), &proxies()).hostname(), "example.com");
        assert_eq!(trusting(request(&headers, "203.0.113.5"), &proxies()).hostname(), "internal");
    }

    /// A trusted proxy's `X-Forwarded-Port` when it is a number, else the port of the host
    /// (`packages/http/src/Adapter/Swoole/Request.php:125-137`); no other caller's is believed.
    #[test]
    fn a_forwarded_port_is_believed_of_a_trusted_proxy() {
        let port = |headers: &[(&str, &str)], remote: &str| trusting(request(headers, remote), &proxies()).port();
        let headers = [("host", "internal:8080"), ("x-forwarded-port", "9000, 443")];
        assert_eq!(port(&headers, "10.0.0.1"), "443");
        assert_eq!(port(&headers, "203.0.113.5"), "8080");
        let headers = [("host", "internal:8080"), ("x-forwarded-host", "example.com:8443")];
        assert_eq!(port(&headers, "10.0.0.1"), "8443");
        assert_eq!(port(&headers, "203.0.113.5"), "8080");
        let headers = [("host", "internal:8080"), ("x-forwarded-port", "https")];
        assert_eq!(port(&headers, "10.0.0.1"), "8080");
        assert_eq!(port(&[("host", "example.com")], "10.0.0.1"), "");
    }

    /// `getHeaderLine('user-agent', $default)` (`packages/http/src/Request.php:356-365`) over the
    /// one value Swoole keeps of a repeated `User-Agent`, the last.
    #[test]
    fn the_user_agent_is_the_last_one_sent() {
        let one = request(&[("user-agent", "Mozilla/5.0")], "203.0.113.5");
        assert_eq!(user_agent(&one, false, ""), "Mozilla/5.0");
        assert_eq!(user_agent(&one, true, ""), "Mozilla/5.0");
        let two = request(&[("user-agent", "Mozilla/5.0"), ("user-agent", "BadBot")], "203.0.113.5");
        assert_eq!(user_agent(&two, false, ""), "BadBot");
        let two = request(&[("user-agent", "BadBot"), ("User-Agent", "Mozilla/5.0")], "203.0.113.5");
        assert_eq!(user_agent(&two, false, ""), "Mozilla/5.0");
        assert_eq!(user_agent(&request(&[], "203.0.113.5"), true, "UNKNOWN"), "UNKNOWN");
        assert_eq!(user_agent(&request(&[("user-agent", "")], "203.0.113.5"), false, "UNKNOWN"), "");
    }

    /// `getHeaderLine('x-forwarded-user-agent')`, kept when `!empty()` and the caller is an API key
    /// (`src/Appwrite/Utopia/Request.php:297-310`): Swoole keeps every value of this header.
    #[test]
    fn a_repeated_forwarded_user_agent_is_read_whole() {
        let headers = [("user-agent", "sdk"), ("x-forwarded-user-agent", "Mozilla/5.0")];
        assert_eq!(user_agent(&request(&headers, "203.0.113.5"), true, ""), "Mozilla/5.0");
        assert_eq!(user_agent(&request(&headers, "203.0.113.5"), false, ""), "sdk");
        let headers =
            [("user-agent", "sdk"), ("x-forwarded-user-agent", "Mozilla/5.0"), ("x-forwarded-user-agent", "BadBot")];
        assert_eq!(user_agent(&request(&headers, "203.0.113.5"), true, ""), "Mozilla/5.0, BadBot");
        assert_eq!(user_agent(&request(&headers, "203.0.113.5"), false, ""), "sdk");
        for empty in ["", "0"] {
            let headers = [("user-agent", "sdk"), ("x-forwarded-user-agent", empty)];
            assert_eq!(user_agent(&request(&headers, "203.0.113.5"), true, ""), "sdk", "{empty:?}");
        }
    }

    /// `filter_var(trim(getHeaderLine('x-forwarded-ip')), FILTER_VALIDATE_IP)`
    /// (`src/Appwrite/Utopia/Request.php:320-333`).
    #[test]
    fn a_forwarded_ip_is_read_as_written() {
        let forwarded = |values: &[&str]| {
            let headers: Vec<(&str, &str)> = values.iter().map(|value| ("x-forwarded-ip", *value)).collect();
            forwarded_ip(&request(&headers, "203.0.113.5"))
        };
        assert_eq!(forwarded(&["203.0.113.9"]).as_deref(), Some("203.0.113.9"));
        assert_eq!(forwarded(&[" 2001:0DB8:0:0:0:0:0:1 "]).as_deref(), Some("2001:0DB8:0:0:0:0:0:1"));
        assert_eq!(forwarded(&["2001:db8::1"]).as_deref(), Some("2001:db8::1"));
        for invalid in [&["203.0.113.9", "203.0.113.10"][..], &["[::1]"], &["1.2.3.4:80"], &["01.2.3.4"], &[""], &[]] {
            assert_eq!(forwarded(invalid), None, "{invalid:?}");
        }
    }
}
