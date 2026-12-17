//! Request services for typed account actions. Input is read only by the dispatcher.
use super::ActionContext;
use crate::Result;
use crate::database::documents::{Device, User};
use crate::platform::{Mode, Store};
use crate::template::Template;

use serde_json::{Map, Value};
use utopia_database::{Authorization, Document};
use utopia_http::Response;

impl ActionContext<'_> {
    pub fn config(&self) -> &crate::config::Config {
        &self.0.state.config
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

    pub fn has_jwt_header(&self) -> bool {
        !self.0.request.header_or_empty("x-appwrite-jwt").is_empty()
    }

    pub fn client_ip(&self) -> String {
        self.0.client_ip()
    }

    pub fn geo(&self) -> &crate::geo::Geo {
        self.0.geo()
    }

    pub fn text(&self, key: &str, default: Option<&str>) -> String {
        self.0.text(key, default)
    }

    pub async fn check_user_limit(&mut self, console_error: bool) -> Result<()> {
        crate::database::users::check_user_limit(self.0, console_error).await
    }

    pub async fn realtime_sessions_deleted(&self, id: &str) {
        self.0.realtime_sessions_deleted(id).await;
    }

    pub fn set_cookies(&self, response: &mut Response, key: &str, encoded: &str, expire: i64) {
        self.0.set_cookies(response, key, encoded, expire);
    }

    pub fn fallback_session(&self, response: &mut Response, encoded: &str) {
        self.0.fallback_session(response, encoded);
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

    pub fn template_file(&self, name: &str) -> Result<Template> {
        crate::mail::template_file(self.0, name)
    }

    pub fn custom_template(&self, kind: &str) -> Map<String, Value> {
        crate::mail::custom_template(self.0, kind)
    }

    pub fn project_name(&self) -> Value {
        crate::mail::project_name(self.0)
    }

    pub fn alert_smtp(&self, custom: &Map<String, Value>) -> Map<String, Value> {
        crate::mail::alert_smtp(self.0, custom)
    }
}
