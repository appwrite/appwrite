//! Request services for typed account actions. Input is read only by the dispatcher.
use super::ActionContext;
use crate::Result;
use crate::database::documents::{Device, User};
use crate::platform::{Mode, ProjectNames, Store};
use crate::template::Template;
use serde_json::{Map, Value};
use utopia_database::{Authorization, Document};
use utopia_http::Response;

impl ActionContext<'_> {
    pub fn config(&self) -> &crate::config::Config {
        &self.0.state.config
    }

    pub fn callback_scheme(&self) -> String {
        self.0.state.hooks.project_names(&self.0.project).callback_scheme
    }

    pub fn allowed_hostnames(&self) -> Vec<String> {
        self.0.allowed_hostnames()
    }

    pub fn allowed_schemes(&self) -> Vec<String> {
        self.0.allowed_schemes()
    }

    pub fn plan_allows(&self, flag: &str) -> bool {
        self.0.plan_allows(flag)
    }

    pub fn cookie_domain(&self) -> Option<String> {
        self.0.cookie_domain()
    }

    pub fn send(&mut self, response: Response) {
        self.0.send(response);
    }

    /// Whether an answer was sent already ([`ActionContext::send`]).
    pub fn is_sent(&self) -> bool {
        self.0.sent.is_some()
    }

    /// Sends `cookie` with whatever answers the request, an error included.
    pub fn set_cookie(&mut self, cookie: utopia_http::Cookie) {
        self.0.response_cookies.push(cookie);
    }

    /// Admin sessions belong to the console even when managing another project.
    pub fn sessions_project(&self) -> std::sync::Arc<crate::database::Project> {
        if self.0.mode == Mode::Admin { self.0.state.projects.console() } else { self.0.project.clone() }
    }

    pub fn set_user(&mut self, user: User) {
        self.0.user = Some(user);
    }

    pub fn authorization(&self) -> &Authorization {
        &self.0.authorization
    }

    pub fn mode(&self) -> Mode {
        self.0.mode
    }

    pub fn store(&self) -> &Store {
        &self.0.store
    }

    pub fn ip(&self) -> &str {
        &self.0.ip
    }

    // Request metadata only. Parameters stay private to the input readers.
    pub fn origin(&self, default: &str) -> String {
        self.0.request.origin(default)
    }

    pub fn port(&self) -> String {
        self.0.request.port()
    }

    pub fn hostname(&self) -> String {
        self.0.request.hostname()
    }

    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.0.request.cookie(name)
    }

    pub fn has_jwt_header(&self) -> bool {
        !self.0.request.header_or_empty("x-appwrite-jwt").is_empty()
    }

    pub fn geo(&self) -> &crate::geo::Geo {
        self.0.geo()
    }

    /// Counts the request's result under `provider`, a key of the `oAuthProviders` config.
    pub fn count_sign_in(&mut self, provider: &'static str) {
        self.0.extensions.insert(crate::platform::lifecycle::SignInProvider(provider));
    }

    /// Names the account this sign-in or recovery attempt is for, once the action has found it
    /// and before it checks any password, secret or code, so that a failure is audited against
    /// it ([`crate::platform::hooks::shutdown::failures`]).
    pub fn attempted(&mut self, user: &crate::database::documents::User) {
        self.0.extensions.insert(crate::platform::hooks::shutdown::failures::Attempted {
            id: user.id.clone(),
            sequence: user.sequence.clone(),
            kind: user.kind.clone(),
        });
    }

    /// Names `kind` ([`crate::auth::proofs::hash_kind`]) in the log of this password sign-in.
    pub fn log_password_kind(&mut self, kind: &'static str) {
        self.0.extensions.insert(crate::telemetry::PasswordCheck { kind, check: None });
    }

    /// Says in the log of this password sign-in why the stored password was not compared
    /// ([`crate::telemetry::PasswordCheck::check`]).
    pub fn log_password_check(&mut self, reason: &'static str) {
        if let Some(password) = self.0.extensions.get_mut::<crate::telemetry::PasswordCheck>() {
            password.check = Some(reason);
        }
    }

    pub fn metric(&mut self, key: &str, value: i64) {
        self.0.metric(key, value);
    }

    pub fn locale(&self) -> &str {
        &self.0.locale
    }

    pub fn text(&self, key: &str, default: Option<&str>) -> String {
        self.0.text(key, default)
    }

    pub fn has_api_key(&self) -> bool {
        self.0.key.is_some()
    }

    pub fn api_key(&self) -> Option<&crate::auth::ApiKey> {
        self.0.key.as_ref()
    }

    pub fn key_has_scope(&self, scope: &str) -> bool {
        self.0.key.as_ref().is_some_and(|key| key.scopes.iter().any(|s| s == scope))
    }

    pub async fn check_user_limit(&mut self, console_error: bool) -> Result<()> {
        crate::database::users::check_user_limit(self.0, console_error).await
    }

    pub async fn realtime_sessions_deleted(&self, id: &str) {
        self.0.realtime_sessions_deleted(id).await;
    }

    pub async fn realtime_qr_token(&self, token_id: &str, status: &str) {
        self.0.realtime_qr_token(token_id, status).await;
    }

    pub fn set_cookies(&self, response: &mut Response, key: &str, encoded: &str, expire: i64) {
        self.0.set_cookies(response, key, encoded, expire);
    }

    pub fn fallback_session(&self, response: &mut Response, encoded: &str) {
        self.0.fallback_session(response, encoded);
    }

    pub fn fallback_cookie(&self, response: &mut Response, key: &str, encoded: &str) {
        self.0.fallback_cookie(response, key, encoded);
    }

    /// The names of the served project's cookies, whichever mode the request is in.
    pub fn cookie_names(&self) -> ProjectNames {
        self.0.state.hooks.project_names(&self.0.project)
    }

    pub async fn attach_device(&mut self, device: &Device, session: &Document) -> Result<Device> {
        crate::auth::device::attach(self.0, device, session).await
    }

    pub async fn extend_device(&mut self, session: &Document, device: Option<&Device>) -> Result<Option<Device>> {
        crate::auth::device::extend(self.0, session, device).await
    }

    pub fn refresh_device_cookie(&self, response: &mut Response, device: &Device) {
        crate::auth::device::refresh_cookie(self.0, response, device);
    }

    pub async fn enqueue_mail(&self, mail: &crate::mail::Mail) {
        mail.enqueue(self.0).await;
    }

    pub async fn enqueue_mail_required(&self, mail: &crate::mail::Mail) -> Result<()> {
        mail.enqueue_required(self.0).await
    }

    pub fn template_file(&self, name: &str) -> Result<Template> {
        crate::mail::template_file(self.0, name)
    }

    pub fn config_template_path(&self, name: &str) -> String {
        crate::mail::config_template_path(self.0, name)
    }

    pub fn custom_template(&self, kind: &str) -> Map<String, Value> {
        crate::mail::custom_template(self.0, kind, &self.0.locale)
    }

    pub fn mail_platform(&self) -> std::borrow::Cow<'_, Value> {
        crate::mail::platform(self.0)
    }

    pub fn project_name(&self) -> Value {
        crate::mail::project_name(self.0)
    }

    pub fn token_smtp(
        &self,
        custom: &Map<String, Value>,
        subject: &str,
    ) -> (Map<String, Value>, Option<(String, String)>) {
        crate::mail::token_smtp(self.0, custom, subject)
    }
}
