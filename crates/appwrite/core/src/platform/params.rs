//! Route parameters share their validation rules and SDK metadata.

mod account;
mod databases;
pub use databases::{ObserveWrite, WriteObservation};
mod executions;
mod notifications;
mod static_list;
mod usage;

pub use static_list::StaticList;

use std::sync::Arc;

use futures_util::future::BoxFuture;
use serde::Serialize;
use serde_json::{Value, json};
use utopia_database::{Database, Document, Query};

use super::{Context, Hooks, Route};
use crate::Result;
use crate::database::{
    LIMIT_COUNT, Project,
    collections::{self, Schema, StaticSchema},
    cursor,
    documents::{self, Device, Team, User},
    filters,
};
use crate::locale::phones::Phones;
use crate::locale::places::{Catalog, Places};
use crate::response::{Extension, ModelAttribute, Render};
use crate::share::Share;

pub(crate) async fn check_cache_health(cache: &utopia_cache::Cache) -> Result<()> {
    if matches!(cache.ping().await, Ok(true)) {
        return Ok(());
    }
    Err(crate::Error::with_message(crate::ErrorType::GeneralServerError, "Cache failure on: cache"))
}

/// Services available to a typed action. Only the dispatcher validates request
/// input. Deliberately no Deref or accessor to the underlying Context.
///
/// ```compile_fail,E0609
/// use appwrite_core::platform::ActionContext;
/// fn action(context: &mut ActionContext<'_>) {
///     let _ = context.request.params().get("undeclared");
/// }
/// ```
///
/// ```compile_fail,E0609
/// use appwrite_core::platform::ActionContext;
/// fn action(context: &mut ActionContext<'_>) {
///     let _ = context.path_params.first();
/// }
/// ```
///
/// ```compile_fail,E0599
/// use appwrite_core::platform::ActionContext;
/// fn action(context: &mut ActionContext<'_>) {
///     let _ = context.param("undeclared");
/// }
/// ```
///
/// A typed route cannot opt back into the raw context by changing its signature.
///
/// ```compile_fail,E0308
/// use appwrite_core::{Result, action, params, platform::{Context, Reply, params::Bool}};
/// params! { Params { total: param!("total", Bool(true), "Count results.") } }
/// async fn raw(context: &mut Context, _: Params) -> Result<Reply> {
///     let _ = context.request.params();
///     Ok(Reply::new())
/// }
/// let _ = action!(raw, Params);
/// ```
pub struct ActionContext<'a>(&'a mut Context);

impl<'a> ActionContext<'a> {
    #[doc(hidden)]
    pub fn new(context: &'a mut Context) -> Self {
        Self(context)
    }

    pub fn db(&mut self) -> Result<Database> {
        self.0.db()
    }

    /// `$cache`: the cache every process of this server shares.
    pub fn cache(&self) -> Arc<utopia_cache::Cache> {
        self.0.state.cache.clone()
    }

    /// [`super::Hooks::user_created`]: the edition's check of a user `Users\Base::createUser` just
    /// inserted into `db`. A user it refuses is not announced.
    pub async fn user_created(&mut self, db: &Database, user: &Document) -> Result<()> {
        let hooks = self.0.state.hooks.clone();
        let checked = hooks.user_created(&*self.0, db, user).await;
        if checked.is_err() {
            self.forget_user(user.id());
        }
        checked
    }

    /// Leaves out the `users.[userId].create` event of a user the request created and removed again.
    pub fn forget_user(&mut self, id: &str) {
        self.0.listened.lock().unwrap_or_else(|e| e.into_inner()).users.retain(|created| created.id() != id);
    }

    /// [`Context::dispatch`]: runs the listeners of `event`.
    pub async fn dispatch(&mut self, event: &dyn crate::bus::Event) {
        self.0.dispatch(event).await;
    }

    pub fn single_organization(&self) -> bool {
        self.project().is_console() && self.0.state.hooks.single_organization()
    }

    /// Share the PHP lease across all callers. A failed acquisition must
    /// never run the critical section unlocked. Dry runs use only the overlay.
    pub async fn with_organization_lock<T: Send>(&self, section: impl Future<Output = Result<T>> + Send) -> Result<T> {
        use utopia_lock::{Distributed, Lock, Wait};
        if self.is_shadow() || !self.single_organization() {
            return section.await;
        }
        let lock = Distributed::new(self.0.state.lock.leases(), "console:organizations:create", 600);
        match lock.with_lock(Wait::For(std::time::Duration::from_secs(3)), section).await {
            Ok(result) => result,
            Err(utopia_lock::Error::Contention(_)) => Err(crate::Error::new(crate::ErrorType::GeneralResourceLocked)),
            Err(_) => Err(crate::Error::new(crate::ErrorType::GeneralServerError)),
        }
    }

    /// The locks requests share with the PHP API and the workers.
    pub fn locks(&self) -> &crate::locking::Locking {
        &self.0.state.lock
    }

    pub async fn validate_membership_delete(&self, db: &Database, team: &Team, profile: &User) -> Result<()> {
        self.0.state.hooks.validate_membership_delete(db, team, profile).await
    }

    /// The database a document write of `database` goes to (`$getDatabasesDB($database)`), `None`
    /// for one on another server that the edition does not open.
    pub async fn databases_db(&mut self, database: &Document) -> Result<Option<Database>> {
        self.0.databases_db(database).await
    }

    /// [`CommitDeadline`], when the edition set one.
    pub fn commit_deadline(&self) -> Option<std::time::Instant> {
        self.0.extensions.get::<super::CommitDeadline>().map(|deadline| deadline.0)
    }

    /// Expose the operation count alongside the database usage metric.
    pub fn debug_operations(&mut self, count: i64) {
        self.0.response_headers.push(("x-debug-operations", count.to_string()));
    }

    /// A usage metric counted against a resource of the project.
    pub fn resource_metric(&mut self, key: &str, value: i64, kind: &str, id: &str, internal_id: &str) {
        self.0.resource_metric(key, value, kind, id, internal_id);
    }

    /// The request's scoped platform database. It stays read-only in shadow mode
    /// and never uses the project database's dry-run overlay.
    pub fn platform_db(&self) -> Result<Database> {
        self.0.platform_db()
    }

    /// A later schedule write can fail after the function is durable. Invalidate
    /// subscribers before that write, since an error skips normal shutdown.
    pub async fn purge_function_events(&self, db: &Database) -> Result<()> {
        let project = self.project();
        if project.is_console() || project.id.is_empty() || self.is_shadow() || crate::shadow::dry_run().is_some() {
            return Ok(());
        }
        let key = super::hooks::resources::database_listeners::function_events_key(db, &project.id).await;
        // Redis returns the number of removed data fields. Zero still clears
        // the lease, whereas a refused or failed command confirms nothing.
        self.0
            .state
            .cache
            .purge(&key, "")
            .await
            .map_err(|_| crate::Error::new(crate::ErrorType::GeneralCacheUnavailable))?;
        self.0.listened.lock().unwrap_or_else(|e| e.into_inner()).functions = false;
        Ok(())
    }

    /// Open a named project's database under the current request's scope and authorization.
    pub fn project_db(&self, project: &Project) -> Result<Database> {
        self.0.project_db(project)
    }

    pub fn provider_cache(&self) -> Arc<utopia_cache::Cache> {
        Arc::clone(&self.0.state.cache)
    }

    /// Ping the configured cache without exposing adapter errors.
    pub async fn cache_health(&self) -> Result<()> {
        check_cache_health(&self.0.state.cache).await
    }

    /// Check the publisher connection without publishing a message.
    pub async fn pubsub_health(&self) -> Result<()> {
        super::state::check_pubsub_health(self.0.state.pubsub.clone()).await
    }

    /// The jobs waiting on `queue`, or with `failed` those it could not get through. `None` when
    /// the broker cannot count.
    pub async fn queue_size(&self, queue: &str, failed: bool) -> std::result::Result<Option<u64>, String> {
        self.0.state.publisher.size(queue, failed).await
    }

    /// Database health exposes pool aliases and elapsed milliseconds in configuration order.
    pub async fn database_health(&self) -> Result<Vec<(String, u64)>> {
        let pools = crate::config::database_health_pools(&self.0.state.config.databases);
        self.0.state.databases.health(pools).await
    }

    /// Deployment caps peek at all windows before counting any of them.
    pub async fn deployment_limit(
        &mut self,
        key: String,
        limit: i64,
        seconds: i64,
        count: bool,
        enforce: bool,
    ) -> Option<i64> {
        const UNAVAILABLE: &str = "Deployment limit unavailable, skipping this window";
        let now = utopia_database::datetime::Timestamp::now().unix();
        let store = self.0.state.timelimit().map(|store| store.with_failure_notice(UNAVAILABLE));
        let Ok(result) = super::hooks::init::abuse::verdict(store, key, limit, seconds, count, now).await else {
            tracing::warn!("{UNAVAILABLE}");
            return None;
        };
        if !result.limited {
            return None;
        }
        if enforce {
            self.retry_after((result.reset - now).max(0) as u64);
            self.0.response_headers.push(("X-RateLimit-Limit", result.limit.to_string()));
            self.0.response_headers.push(("X-RateLimit-Remaining", "0".into()));
            self.0.response_headers.push(("X-RateLimit-Reset", result.reset.to_string()));
        }
        Some(result.reset)
    }

    /// Advertise how long to wait before retrying a busy upload.
    pub fn retry_after(&mut self, seconds: u64) {
        self.0.response_headers.push(("Retry-After", seconds.to_string()));
    }

    /// Mark the request immediately before its first side effect so PHP cannot
    /// replay it, even if the operation later fails. See [`Context::commit`].
    pub fn commit(&mut self) {
        self.0.commit();
    }

    /// Run only after deciding this request can finish without handing it back to PHP.
    pub async fn check_action_limit(&mut self, key: String, limit: i64, seconds: i64) -> Result<()> {
        super::hooks::init::abuse::action_limit(self.0, key, limit, seconds).await
    }

    /// Check this and [`crate::shadow::dry_run`] before external delivery.
    pub fn is_shadow(&self) -> bool {
        self.0.state.is_shadow()
    }

    /// The plan limit for a single transaction, if one is configured.
    pub fn transaction_size_limit(&self) -> Option<i64> {
        self.0.transaction_size_limit()
    }

    /// The most documents a bulk write answers with.
    pub fn database_batch_limit(&self) -> i64 {
        self.0.database_batch_limit()
    }

    /// Consume a value prepared by a request hook exactly once.
    pub fn take_extension<T: Send + Sync + 'static>(&mut self) -> Option<T> {
        self.0.extensions.remove::<T>()
    }

    /// Borrow a typed value supplied by an edition's request hooks.
    pub fn extension<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.0.extensions.get::<T>()
    }

    /// Decline with a fixed reason. After commit this returns a server error
    /// without a fallback header.
    pub fn refuse(&mut self, reason: impl crate::unported::Reason) -> crate::Error {
        crate::unported::refuse(self.0, reason)
    }

    /// [`Context::search`].
    pub fn search(
        &self,
        db: &Database,
        collection: &str,
        queries: Vec<Query>,
        total: bool,
    ) -> BoxFuture<'static, utopia_database::Result<(Vec<Document>, i64)>> {
        self.0.search(db, collection, queries, total)
    }

    /// [`Context::search`] with typed documents.
    pub async fn search_page<T: for<'d> From<&'d Document>>(
        &self,
        db: &Database,
        collection: &str,
        queries: Queries,
        total: bool,
    ) -> Result<(Vec<T>, i64)> {
        let (page, total) = self.search(db, collection, queries.into_inner(), total).await?;
        Ok((documents::all(&page), total))
    }

    /// For plain platform lists, count only when the page cannot determine the total.
    pub async fn search_platform_page<T: for<'d> From<&'d Document>>(
        &self,
        db: &Database,
        collection: &str,
        mut queries: Queries,
        total: bool,
    ) -> Result<(Vec<T>, i64)> {
        queries.default_limit(25);
        let (page, total) = self.0.search_with_page_total(db, collection, queries.into_inner(), total, true).await?;
        Ok((documents::all(&page), total))
    }

    /// Observe other compute lists already using this project's read pool, without reserving a connection.
    pub fn observe_compute_list(&self, db: &Database) -> Option<crate::share::ComputeList> {
        self.0.state.compute_lists.as_ref()?.observe(db, &self.0.project.id, self.0.route.path())
    }

    /// Reserve the project's share before taking a connection. Shadow reads
    /// already have a separate pool that bounds their concurrency.
    pub async fn list_share(&mut self, db: &Database) -> Result<Option<Arc<Share>>> {
        if self.0.state.is_shadow() {
            return Ok(None);
        }
        self.0.state.shares.take(db, &self.0.project.id, self.0.route.path()).await
    }

    /// A key that is not stored. It names the organization that owns the project now, so that a transfer
    /// revokes it.
    pub fn ephemeral_project_key(&self, scopes: &[String], duration: i64) -> String {
        let project = self.project();
        let claims = [
            (crate::auth::PURPOSE_CLAIM, crate::auth::PURPOSE.into()),
            ("projectId", project.id.as_str().into()),
            ("projectSequence", project.sequence.as_str().into()),
            ("teamInternalId", project.team_internal_id.as_str().into()),
            ("scopes", scopes.into()),
        ];
        let claims = claims.into_iter().map(|(name, value)| (name.to_owned(), value)).collect();
        let token = crate::auth::jwt::encode(&self.0.state.config.signing_key, claims, duration);

        format!("ephemeral_{token}")
    }

    pub fn session_jwt(&self, user_id: &str, session_id: &str, duration: i64) -> String {
        let mut claims = serde_json::Map::new();
        claims.insert("projectId".into(), Value::String(self.project().id.clone()));
        claims.insert("userId".into(), Value::String(user_id.to_owned()));
        claims.insert("sessionId".into(), Value::String(session_id.to_owned()));
        crate::auth::jwt::encode(&self.0.state.config.signing_key, claims, duration)
    }

    /// The `team` resource: the `$id` and `$sequence` of the organization the request acts on.
    pub async fn team(&self) -> Result<Option<(String, String)>> {
        let db = self.0.platform_db()?;
        super::hooks::resources::team::load_team(&db, self.0).await
    }

    pub fn project(&self) -> &Project {
        &self.0.project
    }

    pub fn user(&self) -> Option<&User> {
        self.0.user.as_ref()
    }

    pub fn roles_user(&self) -> Option<&User> {
        self.0.roles_user()
    }

    /// The actor is exposed only when the account belongs to an impersonated user.
    pub fn impersonator_id(&self) -> Option<&str> {
        self.0.target_user.as_ref().and(self.user()).map(|actor| actor.id.as_str())
    }

    pub fn account_model<'b>(&'b self, user: &'b User) -> impl Future<Output = Result<Extension>> + Send + 'b {
        self.0.state.hooks.account_model(self.0, user)
    }

    /// [`super::Hooks::database_models`].
    pub fn database_models<'b>(
        &'b self,
        db: &'b Database,
        product: &'b str,
        documents: &'b [Document],
    ) -> BoxFuture<'b, Result<Option<Vec<crate::response::rules::Content>>>> {
        self.0.state.hooks.database_models(self.0, db, product, documents)
    }

    pub fn session_id(&self) -> Option<&str> {
        self.0.session.as_ref().map(|session| session.id.as_str())
    }

    pub async fn auth_device(&mut self) -> Result<Option<Device>> {
        self.0.auth_device().await
    }

    pub fn is_cli(&self) -> bool {
        self.0.request.header_or_empty("x-sdk-language") == "cli"
    }

    /// Effective request scopes for jobs that continue under the caller's grant.
    pub fn request_scopes(&self) -> &[String] {
        &self.0.scopes
    }

    pub fn has_key_header(&self) -> bool {
        !self.0.request.header_or_empty("x-appwrite-key").is_empty()
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        self.0.scopes.iter().any(|granted| granted == scope)
    }

    pub fn is_key(&self) -> bool {
        self.0.is_key()
    }

    /// Whether the request may grant `scopes`, such as to a function or site: a key grants no scope
    /// it does not hold (`Key::mayGrant()`).
    pub fn may_grant<'s>(&self, scopes: impl IntoIterator<Item = &'s String>) -> bool {
        self.0.key.as_ref().is_none_or(|key| scopes.into_iter().all(|scope| key.scopes.contains(scope)))
    }

    /// Whether the GraphQL API made the request for its caller.
    pub fn is_graphql(&self) -> bool {
        self.0.request.header_or_empty("x-appwrite-source") == "graphql"
    }

    pub fn is_privileged(&self) -> bool {
        self.0.is_privileged()
    }

    pub fn country_name(&self, code: &str) -> String {
        self.0.country_name(code)
    }

    pub fn session_attributes(&self) -> &'static [&'static str] {
        self.0.state.hooks.session_attributes(self.0)
    }

    pub fn team_attributes(&self) -> &'static [ModelAttribute] {
        self.0.state.hooks.team_attributes(self.0)
    }

    pub fn function_attributes(&self) -> &'static [ModelAttribute] {
        self.0.state.hooks.function_attributes(self.0)
    }

    pub fn key_attributes(&self) -> &'static [ModelAttribute] {
        self.0.state.hooks.key_attributes(self.0)
    }

    pub fn site_attributes(&self) -> &'static [ModelAttribute] {
        self.0.state.hooks.site_attributes(self.0)
    }

    pub fn rule_attributes(&self) -> &'static [ModelAttribute] {
        self.0.state.hooks.rule_attributes(self.0)
    }

    pub fn team_model(&self, team: &Team) -> Option<Extension> {
        self.0.state.hooks.team_model(self.0, team)
    }

    pub fn alert_registry(&self) -> super::AlertRegistry {
        self.0.state.hooks.alert_registry()
    }

    pub fn monitor_model(&self) -> Result<Option<super::ModelExtension>> {
        self.0.state.hooks.monitor_model(self.0)
    }

    pub fn alert_model(&self) -> Result<Option<super::ModelExtension>> {
        self.0.state.hooks.alert_model(self.0)
    }

    pub fn policies(&self) -> &'static [super::ProjectPolicy] {
        self.0.state.hooks.policies()
    }

    pub fn render(&self) -> Render {
        self.0.render()
    }

    pub fn session(&self) -> Option<&crate::database::documents::Session> {
        self.0.session.as_ref()
    }

    pub fn user_mut(&mut self) -> Option<&mut User> {
        self.0.user.as_mut()
    }

    pub fn password_dictionary(&self) -> &std::collections::HashSet<String> {
        &self.0.state.dictionary
    }

    pub async fn is_pwned(&self, password: &str) -> Result<bool> {
        self.0.state.pwned.is_pwned(password).await
    }

    pub fn check_email_policy(&self, meta: &crate::database::users::Metadata) -> Result<()> {
        crate::database::users::check_email_policy(self.0, meta)
    }

    pub async fn validate_password(&self, password: &str, user: Option<&User>) -> Result<()> {
        self.0.state.hooks.password_validator(self.0, password, user).await
    }

    /// The range of a file the request asks for: `None` without a `Range` header, `Some(None)` when
    /// it is malformed.
    pub fn range(&self) -> Option<Option<utopia_http::Range>> {
        let header = self.0.request.header_line("range").unwrap_or_default();
        (!header.is_empty() && header != "0").then(|| self.0.request.range())
    }

    pub fn user_agent(&self, default: &str) -> String {
        self.0.user_agent(default)
    }

    pub fn events(&mut self) -> &mut super::EventState {
        &mut self.0.events
    }

    pub fn client_ip(&self) -> String {
        self.0.client_ip()
    }

    pub async fn client_country(&self) -> String {
        self.0.geo().country_code(&self.client_ip()).await.to_lowercase()
    }

    pub fn queue_delete(&mut self, kind: &str, document: Value) {
        let message = crate::event::delete_message(&self.project().message_payload(), kind, document);
        self.0.events.deletes.push(message);
    }

    /// [`Self::queue_delete`], published now rather than after the answer.
    pub async fn enqueue_delete(&self, kind: &str, document: Value) {
        let message = crate::event::delete_message(&self.project().message_payload(), kind, document);
        self.0.enqueue(&self.0.state.config.queue_deletes, &message).await;
    }

    /// Publish once after a committed write. An error may follow broker acceptance,
    /// so never retry, and answer only a full queue in the broker's words. While the
    /// queue is known to be disconnected the job is not kept for the next connection.
    pub async fn enqueue_required<T: Serialize>(&self, queue: &str, message: &T) -> Result<()> {
        Ok(self.0.state.publisher.publish_required(queue, message).await?)
    }

    /// Synchronous cleanup for actions where a publisher exception fails the request. What it cleans up
    /// after is already deleted, so the job may be kept for the next connection.
    pub async fn enqueue_delete_required(&self, kind: &str, document: Value) -> Result<()> {
        let message = crate::event::delete_message(&self.project().message_payload(), kind, document);
        Ok(self.0.state.publisher.publish(&self.0.state.config.queue_deletes, &message).await?)
    }

    pub fn event_param(&mut self, key: &str, value: impl Into<String>) {
        self.0.event_param(key, value);
    }

    pub fn event_payload<T: Serialize>(&mut self, payload: &T) {
        self.0.event_payload(payload);
    }

    pub fn event_payload_sensitive<T: Serialize>(&mut self, payload: &T, sensitive: &[&'static str]) {
        self.0.event_payload_sensitive(payload, sensitive);
    }

    pub async fn mqtt_revoke(&self, user_id: &str) {
        self.0.mqtt_revoke(user_id).await;
    }

    pub async fn mqtt_unsubscribe(&self, user_id: &str, topic_id: &str) {
        self.0.mqtt_unsubscribe(user_id, topic_id).await;
    }

    pub async fn delete_presences(&mut self, user: &User) {
        self.0.delete_presences(user).await;
    }

    pub fn clear_fallback_cookies(&self, response: &mut super::Reply) {
        self.0.clear_fallback_cookies(response);
    }

    pub fn clear_session_cookies(&self, response: &mut super::Reply) {
        self.0.clear_session_cookies(response);
    }

    pub fn created<T: Serialize>(&self, model: &T) -> super::Reply {
        self.0.created(model)
    }

    pub fn no_content(&self) -> super::Reply {
        self.0.no_content()
    }

    pub async fn user_locale(&self) -> Option<crate::locale::user::UserLocale> {
        crate::locale::user::UserLocale::lookup(self.0).await
    }

    pub fn phones(&self) -> Option<Phones> {
        let state = &self.0.state;
        Some(Phones::translated(state.phone_codes.as_deref()?, state.translations.for_code(&self.0.locale)))
    }

    pub fn places(&self, catalog: Catalog) -> Option<Places> {
        let state = &self.0.state;
        let codes = match catalog {
            Catalog::Countries => state.country_codes.as_deref(),
            Catalog::EuropeanUnion => state.eu_codes.as_deref(),
            Catalog::Continents => state.continent_codes.as_deref(),
        }?;
        Some(Places::translated(catalog, codes, state.translations.for_code(&self.0.locale)))
    }

    pub fn locale_currencies(&self) -> Option<&[crate::locale::currencies::Currency]> {
        self.0.state.locale_currencies.as_deref()
    }

    pub fn locale_languages(&self) -> Option<&[crate::locale::languages::Language]> {
        self.0.state.locale_languages.as_deref()
    }

    pub fn runtime_stages(&self) -> &crate::runtimes::Stages {
        self.0.runtime_stages()
    }

    pub fn site_frameworks(&self) -> Option<&[crate::sites::Framework]> {
        self.0.state.site_frameworks.as_deref()
    }

    pub fn site_templates(&self) -> Option<&[crate::sites::Template]> {
        self.0.state.site_templates.as_deref()
    }

    /// The frameworks and templates of Functions; `None` when this server lacks their files.
    pub fn compute(&self) -> Option<&crate::compute::Catalogs> {
        self.0.state.compute.as_ref()
    }

    /// The plan of the request's project ([`super::Hooks::plan`]).
    pub fn plan(&self) -> Option<serde_json::Map<String, Value>> {
        self.0.state.hooks.plan(self.0)
    }

    /// The permissions of a function, a site or a variable of either in the request's project
    /// ([`super::Hooks::compute_permissions`]).
    pub fn compute_permissions(&self) -> Vec<String> {
        let project = self.project();
        self.0.state.hooks.compute_permissions(project.team_id.as_deref().unwrap_or_default(), &project.id)
    }

    pub fn organization_scopes(&self) -> Option<&[crate::console::Scope]> {
        self.0.state.organization_scopes.as_deref()
    }

    pub async fn default_email_template(
        &self,
        template_id: String,
        locale: String,
    ) -> Option<crate::console::email::EmailTemplate> {
        crate::console::email::render(&self.0.state, template_id, locale).await
    }

    /// The built-in texts a project's email template falls back to.
    pub async fn email_texts(&self, template_id: &str, locale: &str) -> Option<crate::console::email::Texts> {
        crate::console::email::texts(&self.0.state, template_id, locale, true).await
    }

    /// The answer of every route that shows the project, `row` being it as stored. Formats before 1.9.5
    /// have another shape, which PHP serves.
    pub fn project_answer(&self, row: &Document) -> Result<serde_json::Map<String, Value>> {
        let render = self.render();
        let model = crate::response::project::ProjectModel::new(row, &self.0.state.switches, render);
        let Value::Object(mut answer) =
            serde_json::to_value(&model).map_err(|error| crate::Error::internal(error.to_string()))?
        else {
            return Err(crate::Error::internal("The project is not an object"));
        };
        self.0.state.hooks.project_model(self.0, row, &mut answer);
        if render.before(2, 3, 0) {
            answer.insert("devKeys".to_owned(), Value::Array(Vec::new()));
        }

        Ok(answer)
    }

    pub fn video_codec_enabled(&self, codec: &str) -> bool {
        self.0.state.video_codecs.iter().any(|enabled| enabled == codec)
    }

    /// Write `updates` to the request's project. The next request of any process reads them.
    /// The stored row after the update, without its platforms, keys and webhooks.
    pub async fn update_project(&mut self, updates: Document) -> Result<Document> {
        let db = self.platform_db()?;
        let id = self.project().id.clone();
        self.commit();
        let skipped = filters::names(filters::PROJECTS_SUBQUERIES);
        let write = db.skip_filters(Some(skipped.as_slice()), db.update_document("projects", &id, updates));
        let project = db.authorization().skip(write).await?;
        self.forget_project(&db).await?;
        Ok(project)
    }

    /// Work the updates out from the locked row, so concurrent changes to the same attribute are kept.
    pub async fn change_project<T: Send>(
        &mut self,
        change: impl Fn(&Document) -> Result<(Document, T)> + Send + Sync,
    ) -> Result<(Document, T)> {
        let db = self.platform_db()?;
        let id = self.project().id.clone();
        db.authorization().skip(self.change_project_by_id(&db, &id, change)).await
    }

    /// [`Self::change_project`] for a console route, which names the project in its path: with the
    /// permissions `db` has, so that a caller reaches only the projects they may change.
    pub async fn change_project_by_id<T: Send>(
        &mut self,
        db: &Database,
        id: &str,
        change: impl Fn(&Document) -> Result<(Document, T)> + Send + Sync,
    ) -> Result<(Document, T)> {
        self.commit();
        let skipped = filters::names(filters::PROJECTS_SUBQUERIES);
        let transaction = db.with_transaction(|| async {
            let row = db.get_document("projects", id, Vec::new(), true).await?;
            if row.is_empty() {
                return Ok(Err(crate::Error::new(crate::ErrorType::ProjectNotFound)));
            }
            let (updates, result) = match change(&row) {
                Ok(changed) => changed,
                Err(error) => return Ok(Err(error)),
            };
            let project = db.update_document("projects", id, updates).await?;
            Ok(Ok((project, result)))
        });
        let changed = db.skip_filters(Some(skipped.as_slice()), transaction).await??;
        // A concurrent read can cache the old row before the transaction commits.
        self.forget_project_by_id(db, id).await?;
        Ok(changed)
    }

    /// The project's document carries its platforms, keys and webhooks. Call this after changing one.
    pub async fn forget_project(&self, db: &Database) -> Result<()> {
        self.forget_project_by_id(db, &self.project().id).await
    }

    pub async fn forget_project_by_id(&self, db: &Database, id: &str) -> Result<()> {
        db.purge_cached_document("projects", id).await?;
        self.forget_local_project(id);
        Ok(())
    }

    /// Drop the in-process copy when the database has already purged its document cache.
    pub fn forget_local_project(&self, id: &str) {
        self.0.state.projects.forget(id);
    }

    pub async fn check_rule_domain(&self, domain: &str) -> Result<()> {
        let state = &self.0.state;
        state.config.rule_domains.validate(domain, &state.platform_hostnames())?;
        let db = self.platform_db()?;
        // A domain is unique across all projects. Only disclose whether it is taken.
        let rule = db.authorization().skip(db.find_one("rules", vec![Query::equal("domain", [domain])])).await?;
        if !rule.is_empty() {
            return Err(crate::Error::new(crate::ErrorType::ResourceAlreadyExists));
        }
        Ok(())
    }

    pub fn avatar_font(&self) -> Option<Arc<[u8]>> {
        self.0.state.avatars.font.clone()
    }

    /// An image, kept by clients as `cache_control` says.
    pub fn image(&mut self, mime_type: &str, data: impl Into<bytes::Bytes>, cache_control: &str) -> super::Reply {
        // PHP appends this after the cache hook's miss headers.
        self.0.response_headers.push(("cache-control", cache_control.to_owned()));
        super::Reply::with_body(utopia_http::StatusCode::OK, mime_type, data)
    }

    pub fn console_variables(&self) -> Option<&crate::console::variables::Settings> {
        self.0.state.console_variables.as_ref()
    }

    pub fn project_scopes(&self) -> Option<&[crate::console::Scope]> {
        self.0.state.project_scopes.as_deref()
    }

    pub fn locale_codes(&self) -> Option<&[crate::locale::codes::Code]> {
        self.0.state.locale_codes.as_deref()
    }

    pub fn ok<T: Serialize>(&self, model: &T) -> super::Reply {
        self.0.ok(model)
    }
}

/// A validator's SDK declaration. Only Rust handlers need a runtime input reader.
pub trait Parameter {
    fn metadata(&self) -> Value;

    /// A field may include its configured choices in the SDK description.
    fn description(&self, text: &str) -> String {
        text.to_owned()
    }
}

pub trait Input: Parameter {
    type Output;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output>;
}

pub struct Uid;
impl Input for Uid {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &crate::validators::uid())
    }
}
impl Parameter for Uid {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "UID"})
    }
}

pub struct CustomId;
impl Input for CustomId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &crate::validators::CustomId)
    }
}
impl Parameter for CustomId {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "CustomId"})
    }
}

/// The ID of a new user or team.
pub struct RoleId;
impl Input for RoleId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &crate::validators::RoleId)
    }
}
impl Parameter for RoleId {
    fn metadata(&self) -> Value {
        CustomId.metadata()
    }
}

pub struct OptionalEmail;
impl Input for OptionalEmail {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &utopia_emails::EmailValidator::default())?.unwrap_or_default())
    }
}
impl Parameter for OptionalEmail {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Email", "optional": true})
    }
}

pub struct OptionalUid;
impl Input for OptionalUid {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &crate::validators::uid())?.unwrap_or_default())
    }
}
impl Parameter for OptionalUid {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "UID", "optional": true})
    }
}

/// UID length depends on the project database adapter.
pub struct ProjectUid;
impl Input for ProjectUid {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.db()?;
        context.required_str(name, &crate::validators::uid_for(&db))
    }
}
impl Parameter for ProjectUid {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "UID", "injections": ["dbForProject"]})
    }
}

/// UID length depends on the platform database adapter.
pub struct PlatformUid;
impl Input for PlatformUid {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.platform_db()?;
        context.required_str(name, &crate::validators::uid_for(&db))
    }
}
impl Parameter for PlatformUid {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "UID", "injections": ["dbForPlatform"]})
    }
}

/// A [`CustomId`] whose length depends on the platform database adapter.
pub struct PlatformCustomId;
impl Input for PlatformCustomId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.platform_db()?;
        context.required_str(name, &crate::validators::ProjectCustomId(db.max_uid_length()))
    }
}
impl Parameter for PlatformCustomId {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "CustomId", "injections": ["dbForPlatform"]})
    }
}

/// A [`CustomId`] whose length depends on the project database adapter.
pub struct ProjectCustomId;
impl Input for ProjectCustomId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.db()?;
        context.required_str(name, &crate::validators::ProjectCustomId(db.max_uid_length()))
    }
}
impl Parameter for ProjectCustomId {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "CustomId", "injections": ["dbForProject"]})
    }
}

/// Session and device routes accept the current resource as their default.
pub struct CurrentUid;
impl Input for CurrentUid {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.optional_str(name, "current", &crate::validators::uid())
    }
}
impl Parameter for CurrentUid {
    fn metadata(&self) -> Value {
        json!({"default": "current", "validator": "UID", "optional": true})
    }
}

pub struct RequiredText(pub usize);
impl Input for RequiredText {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &utopia_validators::object::Text::new(self.0))
    }
}
impl Parameter for RequiredText {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Text", "max": self.0})
    }
}

/// A required field that accepts an empty string to clear a value.
pub struct ClearableText(pub usize);
impl Input for ClearableText {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &utopia_validators::object::Text::with_min(self.0, 0))
    }
}
impl Parameter for ClearableText {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Text", "max": self.0, "min": 0})
    }
}

pub struct RequiredBool(pub utopia_validators::object::Boolean);
impl Input for RequiredBool {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(php_std::value::truthy(&context.required(name, &self.0)?))
    }
}
impl Parameter for RequiredBool {
    fn metadata(&self) -> Value {
        json!({"default": false, "validator": "Boolean", "loose": self.0.loose})
    }
}

pub struct Assoc;
impl Input for Assoc {
    type Output = Value;
    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        context.required(name, &utopia_validators::object::Assoc::default())
    }
}
impl Parameter for Assoc {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Assoc"})
    }
}

pub struct Bool(pub bool);
impl Input for Bool {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        context.optional_bool(name, self.0)
    }
}
impl Parameter for Bool {
    fn metadata(&self) -> Value {
        json!({"default": self.0, "validator": "Boolean", "optional": true})
    }
}

pub struct Text(pub usize, pub &'static str);
impl Input for Text {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let validator = utopia_validators::object::Text::new(self.0);
        Ok(context.optional_str(name, self.1, &validator)?.unwrap_or_default())
    }
}
impl Parameter for Text {
    fn metadata(&self) -> Value {
        json!({"default": self.1, "validator": "Text", "max": self.0, "optional": true})
    }
}

/// Static list validators differ by the fields accepted by each endpoint.
pub struct StaticQueries(pub &'static str);

impl Parameter for StaticQueries {
    fn metadata(&self) -> Value {
        json!({"validator":self.0,"default":[],"optional":true})
    }
}

/// Only `limit` and `offset`: `new Base([new Limit(), new Offset()])`.
pub struct LimitOffset;

impl Parameter for LimitOffset {
    fn metadata(&self) -> Value {
        StaticQueries("LimitOffset").metadata()
    }
}

impl Input for LimitOffset {
    type Output = Slice;

    fn read(&self, context: &mut Context, name: &str) -> Result<Slice> {
        use utopia_database::validator::{queries::base, query};
        let validator = base::Queries::new(
            vec![Arc::new(query::limit::Limit::default()), Arc::new(query::offset::Offset::default())],
            0,
        );
        let queries = Query::group_by_type(&context.named_queries(name, &validator)?)?;
        let size = |value: i64| usize::try_from(value).unwrap_or_default();
        Ok(Slice { offset: queries.offset.map_or(0, size), limit: queries.limit.map_or(usize::MAX, size) })
    }
}

/// The part of a list a caller asked for.
pub struct Slice {
    offset: usize,
    limit: usize,
}

impl Slice {
    pub fn of<T>(&self, items: Vec<T>) -> Vec<T> {
        items.into_iter().skip(self.offset).take(self.limit).collect()
    }
}

/// Runtime counterpart of the PHP-only static query declaration.
pub struct StaticQueryList(pub &'static StaticSchema, pub &'static str);

impl Parameter for StaticQueryList {
    fn metadata(&self) -> Value {
        StaticQueries(self.1).metadata()
    }
}

pub struct QueryList(pub &'static Schema, pub &'static str);
impl Input for QueryList {
    type Output = Queries;
    fn read(&self, context: &mut Context, name: &str) -> Result<Queries> {
        context.named_queries(name, &self.0.validator()).map(Queries)
    }
}
impl Parameter for QueryList {
    fn metadata(&self) -> Value {
        json!({"default": [], "validator": self.1, "optional": true})
    }
}

/// A [`QueryList`] that also accepts the fields an edition adds, which its hooks name.
pub struct ExtendedQueries(pub QueryList, pub fn(&dyn Hooks) -> &'static [collections::Field]);

impl Input for ExtendedQueries {
    type Output = Queries;

    fn read(&self, context: &mut Context, name: &str) -> Result<Queries> {
        let Self(QueryList(schema, _), fields) = self;
        let validator = schema.validator_with(fields(context.state.hooks.as_ref()));
        context.named_queries(name, &validator).map(Queries)
    }
}

impl Parameter for ExtendedQueries {
    fn metadata(&self) -> Value {
        self.0.metadata()
    }
}

/// A [`QueryList`] whose fields the API names differently than the collection stores them, as
/// `(name, stored)`. Both names are accepted.
pub struct AliasedQueries(pub QueryList, pub &'static [(&'static str, &'static str)]);

impl Input for AliasedQueries {
    type Output = Queries;

    fn read(&self, context: &mut Context, name: &str) -> Result<Queries> {
        let Self(QueryList(schema, _), aliases) = self;
        context.aliased_queries(name, &schema.validator(), aliases).map(Queries)
    }
}

impl Parameter for AliasedQueries {
    fn metadata(&self) -> Value {
        self.0.metadata()
    }
}

/// Accept select queries only for fields exposed by this route.
pub struct SelectableQueries(pub QueryList, pub &'static [&'static str]);

impl Input for SelectableQueries {
    type Output = Queries;

    fn read(&self, context: &mut Context, name: &str) -> Result<Queries> {
        let Self(QueryList(schema, _), fields) = self;
        context.named_queries(name, &schema.validator_selecting(fields)).map(Queries)
    }
}

impl Parameter for SelectableQueries {
    fn metadata(&self) -> Value {
        self.0.metadata()
    }
}

pub struct Queries(Vec<Query>);

impl Queries {
    pub fn push(&mut self, query: Query) {
        self.0.push(query);
    }

    pub fn search(&mut self, term: &str) {
        if !term.is_empty() {
            self.push(Query::search("search", term));
        }
    }

    /// Name the stored attribute in filters and orders, also inside `and` and `or`.
    pub fn rename(&mut self, public: &[&str], stored: &str) {
        self.0.iter_mut().for_each(|query| rename(query, public, stored));
    }

    /// Convert the values of filters on `attributes`, also inside `and` and `or`. `convert` gets the
    /// filter's method, the position of the value and the value.
    pub fn convert(&mut self, attributes: &[&str], convert: fn(utopia_query::Method, usize, i64) -> i64) {
        self.0.iter_mut().for_each(|query| convert_values(query, attributes, convert));
    }

    /// Apply a limit only when the caller supplied none.
    pub fn default_limit(&mut self, limit: i64) {
        if !self.0.iter().any(|query| query.method() == utopia_query::Method::Limit) {
            self.push(Query::limit(limit));
        }
    }

    /// Apply a chronological default only when the caller supplied no ordering.
    pub fn default_order_asc(&mut self, attribute: &str) {
        use utopia_query::Method;
        if !self.0.iter().any(|q| matches!(q.method(), Method::OrderAsc | Method::OrderDesc | Method::OrderRandom)) {
            self.push(Query::order_asc(attribute, None));
        }
    }

    /// Count matching rows without pagination, and skip the count entirely when disabled.
    pub async fn find_page<T: for<'a> From<&'a Document>>(
        self,
        db: &Database,
        collection: &str,
        total: bool,
    ) -> Result<(Vec<T>, i64)> {
        let filters = Query::group_by_type(&self.0)?.filters;
        let items = documents::find(db, collection, self.0).await?;
        let count = if total { db.count(collection, filters, Some(LIMIT_COUNT)).await? } else { 0 };
        Ok((items, count))
    }

    pub fn into_inner(self) -> Vec<Query> {
        self.0
    }

    /// Missing and invisible cursors have the same public error.
    pub async fn resolve_cursor<T: for<'a> From<&'a Document>>(
        &mut self,
        db: &Database,
        collection: &str,
        label: &str,
        visible: impl FnOnce(&T) -> bool,
    ) -> Result<()> {
        cursor::resolve_visible_cursor(db, collection, &mut self.0, label, |doc| visible(&T::from(doc))).await
    }
}

fn convert_values(
    query: &mut utopia_query::Query,
    attributes: &[&str],
    convert: fn(utopia_query::Method, usize, i64) -> i64,
) {
    use utopia_query::{Array, Method, Object, Value};

    let method = query.method();
    let nested = matches!(method, Method::And | Method::Or);
    if !nested && !attributes.contains(&query.attribute()) {
        return;
    }

    let mut values = Array::with_capacity(query.values().len());
    for (position, (key, value)) in query.values().iter().enumerate() {
        let mut value = value.clone();
        match &mut value {
            Value::Ext(Object::Query(child)) if nested => convert_values(child, attributes, convert),
            Value::Int(number) if !nested => *number = convert(method, position, *number),
            _ => {}
        }
        values.set(key.to_owned(), value);
    }
    query.set_values(values);
}

fn rename(query: &mut utopia_query::Query, public: &[&str], stored: &str) {
    use utopia_query::{Array, Method, Object, Value};

    if matches!(query.method(), Method::And | Method::Or) {
        let mut values = Array::with_capacity(query.values().len());
        for (index, value) in query.values().iter() {
            let mut value = value.clone();
            if let Value::Ext(Object::Query(child)) = &mut value {
                rename(child, public, stored);
            }
            values.set(index.to_owned(), value);
        }
        query.set_values(values);
    } else if public.contains(&query.attribute()) {
        query.set_attribute(stored);
    }
}

pub struct Param<K> {
    pub name: &'static str,
    pub input: K,
    pub description: &'static str,
    pub example: Option<&'static str>,
}

impl<K: Input> Param<K> {
    pub fn read(&self, context: &mut Context) -> Result<K::Output> {
        self.input.read(context, self.name)
    }
}

impl<K: Parameter> Param<K> {
    pub fn metadata(&self) -> Value {
        let mut value = self.input.metadata();
        value["name"] = self.name.into();
        value["description"] = self.input.description(self.description).into();
        if let Some(example) = self.example {
            value["example"] = example.into();
        }
        value
    }
}

#[macro_export]
macro_rules! param {
    ($name:literal, $input:expr, $description:literal) => {
        $crate::platform::params::Param { name: $name, input: $input, description: $description, example: None }
    };
    ($name:literal, $input:expr, $description:literal, example: $example:literal) => {
        $crate::platform::params::Param {
            name: $name,
            input: $input,
            description: $description,
            example: Some($example),
        }
    };
}

/// Generate the action's input type and the route's ordered parameter list together.
///
/// ```
/// use appwrite_core::{Result, params, route, ok};
/// use appwrite_core::platform::{ActionContext, Labels, Reply, Route, params::{Bool, Uid, Text, QueryList}};
/// use appwrite_core::database::collections;
/// use utopia_http::Method;
///
/// params! { Params {
///     team_id: param!("teamId", Uid, "Team ID."),
///     queries: param!("queries", QueryList(&collections::MEMBERSHIPS, "Memberships"), "Filters."),
///     search: param!("search", Text(256, ""), "Search term.", example: "admins"),
///     total: param!("total", Bool(true), "Count results."),
/// } }
/// async fn action(_: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
///     let _: bool = params.total;
///     Ok(Reply::new())
/// }
/// const ROUTE: Route = route!(
///     Method::GET, "/v1/teams/:teamId/memberships", namespace: "teams",
///     name: "listTeamMemberships", sdk: "listMemberships", scopes: &["teams.read"],
///     groups: &[], labels: Labels::NONE,
///     summary: "List memberships", description: "List team members.",
///     group: "teams", auth: &["Key"], params: Params, responses: &[ok!("membershipList")],
///     action: action,
/// );
/// let spec = ROUTE.spec().unwrap();
/// assert_eq!(spec["params"][0]["name"], "teamId");
/// assert_eq!(spec["params"][2]["max"], 256);
/// assert_eq!(spec["params"][2]["example"], "admins");
/// assert_eq!(spec["params"][3]["default"], true);
/// assert_eq!(spec["responses"][0]["model"], "membershipList");
/// ```
///
/// ```compile_fail,E0609
/// use appwrite_core::{params, platform::params::Bool};
/// params! { Params { total: param!("total", Bool(true), "Count results.") } }
/// fn action(params: Params) { let _ = params.undeclared; }
/// ```
#[macro_export]
macro_rules! params {
    // PHP supplies the runtime validator. Emit only the ordered field declarations.
    (spec $params:ident { $($param:expr),* $(,)? }) => {
        struct $params;
        impl $params {
            const FIELDS: &'static [$crate::platform::params::Field] = &[$(|| $param.metadata(),)*];
        }
    };
    // A unit variant selects a validator while the enum supplies its Input::Output.
    ($params:ident { $($field:ident: param!($name:literal, $kind:ident $(:: $variant:ident)? $(($($arg:expr),*))?, $doc:literal $(, example: $example:literal)?)),* $(,)? }) => {
        pub struct $params {
            $(pub $field: <$kind as $crate::platform::params::Input>::Output,)*
        }
        impl $params {
            pub fn read(context: &mut $crate::platform::Context) -> $crate::Result<Self> {
                let _ = context;
                Ok(Self { $($field: $crate::param!($name, $kind $(:: $variant)? $(($($arg),*))?, $doc $(, example: $example)?).read(context)?,)* })
            }
            pub const FIELDS: &'static [$crate::platform::params::Field] = &[
                $(|| $crate::param!($name, $kind $(:: $variant)? $(($($arg),*))?, $doc $(, example: $example)?).metadata(),)*
            ];
        }
    };
}

pub type Field = fn() -> Value;

/// Ordered inputs for one SDK method on a shared HTTP route.
#[derive(Clone, Copy, Debug)]
pub enum SdkParameter {
    Required(&'static str),
    Optional(&'static str),
}

/// Consecutive models with the same status are alternatives for one response.
fn sdk_responses(responses: &[(u16, &str)]) -> Value {
    responses
        .chunk_by(|a, b| a.0 == b.0)
        .map(|variants| {
            let (code, first) = variants[0];
            let model = if variants.len() == 1 {
                Value::from(first)
            } else {
                variants.iter().map(|(_, model)| Value::from(*model)).collect()
            };
            json!({"code": code, "model": model})
        })
        .collect()
}

fn sdk_parameters(parameters: &[SdkParameter]) -> Value {
    parameters
        .iter()
        .map(|param| {
            let (name, optional) = match param {
                SdkParameter::Required(name) => (name, false),
                SdkParameter::Optional(name) => (name, true),
            };
            json!({"name": name, "optional": optional})
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct SdkMethod {
    pub deprecated: Option<SdkDeprecation>,
    pub name: &'static str,
    pub summary: &'static str,
    pub description: &'static str,
    pub auth: &'static [&'static str],
    pub parameters: &'static [SdkParameter],
    pub responses: &'static [(u16, &'static str)],
}

#[derive(Clone, Copy, Debug)]
pub struct SdkDeprecation {
    pub since: &'static str,
    pub replacement: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub enum SdkOptions {
    /// The SDK packages the supplied directory before uploading the deployment.
    PackageUpload,
    /// Ordered security schemes for SDK location URLs.
    LocationAuth(&'static [&'static str]),
    /// The main method uses the route's metadata and a subset of its inputs.
    Overloads {
        /// Use the HTTP summary unless the SDK method has its own.
        summary: Option<&'static str>,
        parameters: &'static [SdkParameter],
        deprecated: Option<SdkDeprecation>,
        additional: &'static [SdkMethod],
    },
    Default,
    /// The deprecated SDK spelling remains visible in generated documentation.
    PublicAlias,
    /// The current name precedes its deprecated alias.
    CurrentFirst,
    Deprecated {
        since: &'static str,
        replacement: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Contract {
    /// Build named request examples only when the SDK export is requested.
    pub request_examples: Option<fn() -> Value>,
    pub options: SdkOptions,
    /// Visibility of the current SDK method, independent of deprecated spellings.
    pub public: bool,
    /// PHP preserves a list label even when only the current SDK method remains.
    pub sdk_aliases: Option<&'static [(&'static str, &'static str)]>,
    /// Account keeps the first (legacy) PHP SDK name for runtime labels.
    pub sdk_current: Option<&'static str>,
    pub summary: &'static str,
    pub description: &'static str,
    pub group: Option<&'static str>,
    /// Hide the entire operation outside preview, including the canonical document.
    pub preview_only: bool,
    /// SDK platforms that expose the operation only in preview builds.
    pub preview_only_platforms: &'static [&'static str],
    pub method_type: Option<&'static str>,
    pub content_type: Option<&'static str>,
    pub auth: &'static [&'static str],
    pub params: &'static [Field],
    /// Consecutive models with the same status are alternatives for one response.
    pub responses: &'static [(u16, &'static str)],
}

#[macro_export]
macro_rules! ok {
    ($model:literal) => {
        (200u16, $model)
    };
}

impl Route {
    /// SDK fields shared by typed routes and modules still migrating their declarations.
    pub fn runtime_metadata(&self) -> Value {
        let limits: Vec<_> = self
            .labels
            .abuse
            .iter()
            .map(|limit| {
                json!({
                    "by": limit.by.iter().map(ToString::to_string).collect::<Vec<_>>(),
                    "limit": limit.limit,
                    "seconds": limit.seconds,
                    "failures": limit.failures,
                    "successes": limit.successes,
                    "everyone": limit.everyone,
                })
            })
            .collect();
        json!({
            "method": self.method.as_str(),
            "path": self.path,
            "aliases": self.aliases,
            "namespace": self.namespace,
            "sdk": self.sdk_method,
            "scopes": self.scopes,
            "limits": limits,
        })
    }

    pub fn spec(&self) -> Option<Value> {
        // Internal HTTP actions can have typed inputs and responses without an SDK label.
        if self.namespace.is_empty() && self.sdk_method.is_empty() {
            return None;
        }
        let contract = self.labels.contract?;
        let mut spec = self.runtime_metadata();
        spec["name"] = self.name.into();
        let current = contract.sdk_current.unwrap_or(self.sdk_method);
        spec["sdk"] = current.into();
        if let SdkOptions::Overloads { summary, parameters, deprecated, additional } = contract.options {
            let mut methods = vec![json!({
                "sdk": current, "sdkSummary": summary.unwrap_or(contract.summary), "parameters": sdk_parameters(parameters),
            })];
            if let Some(deprecation) = deprecated {
                methods[0]["deprecated"] = json!({"since": deprecation.since, "replaceWith": deprecation.replacement});
            }
            for method in additional {
                let mut overload = json!({
                    "sdk": method.name, "sdkSummary": method.summary, "description": method.description,
                    "auth": method.auth, "parameters": sdk_parameters(method.parameters),
                    "responses": sdk_responses(method.responses),
                });
                if let Some(deprecation) = method.deprecated {
                    overload["deprecated"] =
                        json!({"since": deprecation.since, "replaceWith": deprecation.replacement});
                }
                methods.push(overload);
            }
            spec["sdkMethods"] = Value::Array(methods);
        }
        if let SdkOptions::LocationAuth(schemes) = contract.options {
            spec["locationAuth"] = json!(schemes);
        }
        if let SdkOptions::Deprecated { since, replacement } = contract.options {
            spec["deprecated"] = json!({"since": since, "replaceWith": replacement});
        }
        if matches!(contract.options, SdkOptions::CurrentFirst) {
            spec["currentFirst"] = true.into();
        }
        if !contract.public {
            spec["public"] = false.into();
        }
        if let Some(aliases) = contract.sdk_aliases {
            spec["sdkAliases"] = aliases
                .iter()
                .map(|(name, since)| {
                    json!({
                        "sdk": name,
                        "deprecated": {"since": since, "replaceWith": format!("{}.{}", self.namespace, current)},
                        "public": matches!(contract.options, SdkOptions::PublicAlias),
                    })
                })
                .collect();
        }
        if let Some(examples) = contract.request_examples {
            spec["requestExamples"] = examples();
        }
        spec["summary"] = contract.summary.into();
        spec["description"] = contract.description.into();
        spec["group"] = contract.group.into();
        if let Some(method_type) = contract.method_type {
            spec["type"] = method_type.into();
            if method_type == "upload" {
                spec["requestType"] = "multipart/form-data".into();
                if matches!(contract.options, SdkOptions::PackageUpload) {
                    spec["packaging"] = true.into();
                }
            }
        }
        if let Some(content_type) = contract.content_type {
            spec["contentType"] = content_type.into();
        }
        spec["auth"] = json!(contract.auth);
        if contract.preview_only {
            spec["previewOnly"] = true.into();
        } else if !contract.preview_only_platforms.is_empty() {
            spec["previewOnlyPlatforms"] = json!(contract.preview_only_platforms);
        }
        spec["params"] = contract.params.iter().map(|field| field()).collect();
        spec["responses"] = sdk_responses(contract.responses);
        Some(spec)
    }
}
