//! Function rows live in the project database. Their schedules live on the platform.
use crate::unported::Unported;
use appwrite_compute::model::{self, FUNCTION};
use appwrite_core::database::Project;
use appwrite_core::database::documents::{self, Attributes, strings};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Database, Document, Kind, Value, datetime};
use utopia_http::Response;

use super::selection::{Selection, present};
use super::{create, update};

/// Read write prerequisites without materializing variables for the response.
pub(super) async fn load_for_write(db: &Database, id: &str) -> utopia_database::Result<Document> {
    db.skip_filters(
        Some(&["subQueryVariables", "subQueryProjectVariables"]),
        db.get_document("functions", id, Vec::new(), true),
    )
    .await
}

fn configuration(id: &str, name: &str, description: &str, selected: &Selection) -> Result<Document> {
    let installation = selected.installation.as_ref();
    let search = format!("{id} {name} {description} {}", selected.runtime);
    Ok(Document::from_pairs([
        ("name", name.into()),
        ("description", description.into()),
        ("runtime", selected.runtime.as_str().into()),
        ("framework", selected.framework.as_str().into()),
        ("commands", selected.commands.as_str().into()),
        ("entrypoint", selected.entrypoint.as_str().into()),
        ("schedule", selected.schedule.cron.as_str().into()),
        ("interval", Value::Int(selected.schedule.interval)),
        ("search", search.as_str().into()),
        ("installationId", installation.map_or("", Document::id).into()),
        (
            "installationInternalId",
            installation.map_or(Value::Null, |row| documents::internal_id(&row.sequence_text())),
        ),
    ])?)
}

impl create::Params {
    pub(super) async fn save(self, context: &mut ActionContext<'_>) -> Result<Document> {
        check_format(context)?;
        let selected = self.prepare(context).await?;
        let id = if self.function_id == "unique()" { utopia_database::id::unique()? } else { self.function_id };
        check_identity(context.project(), &id)?;
        let mut row = configuration(&id, &self.name, &self.description, &selected)?;
        row.put("$id", id.as_str().into());
        row.put("scheduleId", "".into());
        row.put("version", "v5".into());
        for key in [
            "deploymentId",
            "deploymentInternalId",
            "scheduleInternalId",
            "repositoryId",
            "repositoryInternalId",
            "startCommand",
        ] {
            row.put(key, "".into());
        }
        row.put("execute", strings(&self.execute));
        row.put("events", strings(&self.events));
        row.put("scopes", strings(&self.scopes));
        row.put("live", true.into());
        row.put("enabled", self.enabled.into());
        row.put("logging", self.logging.into());
        row.put("timeout", Value::Int(self.timeout));
        row.put("deploymentRetention", Value::Int(self.deployment_retention));
        row.put("providerRepositoryId", self.provider_repository_id.as_str().into());
        row.put("providerBranch", self.provider_branch.as_str().into());
        row.put("providerRootDirectory", self.provider_root_directory.as_str().into());
        row.put("providerSilentMode", self.provider_silent_mode.into());
        row.put("providerComments", self.provider_comments.into());
        row.put("providerDeployments", self.provider_deployments.into());
        row.put("providerStatuses", self.provider_statuses.into());
        row.put("providerBranches", strings(&self.provider_branches));
        row.put("providerPaths", strings(&self.provider_paths));
        row.put("runtimeSpecification", self.runtime_specification.as_str().into());
        row.put("buildSpecification", self.build_specification.as_str().into());

        let db = context.db()?;
        context.commit();
        let function = db.create_document("functions", row).await.map_err(|error| {
            if error.is_a(Kind::Duplicate) { Error::new(ErrorType::FunctionAlreadyExists) } else { error.into() }
        })?;
        // A failed purge must not interrupt schedule completion. Schedule errors take precedence.
        let purge = context.purge_function_events(&db).await;
        let function = attach(context.project(), &db, &context.platform_db()?, function).await?;
        purge?;
        Ok(function)
    }
}

impl update::Params {
    pub(super) async fn save(self, context: &mut ActionContext<'_>) -> Result<Document> {
        check_format(context)?;
        let prepared = self.prepare(context).await?;
        let platform = context.platform_db()?;
        check_link(context, &platform, &prepared.function).await?;
        let db = context.db()?;
        context.commit();
        let function = self.persist(&db, &prepared).await?;
        // A failed purge must not interrupt schedule completion. Schedule errors take precedence.
        let purge = context.purge_function_events(&db).await;
        let function = finish(context.project(), &db, &platform, function).await?;
        purge?;
        Ok(function)
    }

    /// The initial read decides whether PHP must handle this request. Recheck
    /// those dependencies under the row lock before applying a partial update.
    pub(crate) async fn persist(&self, db: &Database, prepared: &update::Prepared) -> Result<Document> {
        let before = &prepared.function;
        let result = Box::pin(db.with_transaction(|| async {
            let row = load_for_write(db, before.id()).await?;
            if row.is_empty() || row.sequence() != before.sequence() {
                return Ok(Err(ErrorType::FunctionNotFound));
            }
            let changed = |key: &str| row.get(key) != before.get(key);
            if [
                "runtime",
                "framework",
                "deploymentId",
                "deploymentInternalId",
                "installationId",
                "installationInternalId",
                "providerRepositoryId",
                "repositoryId",
                "repositoryInternalId",
                "scheduleId",
                "scheduleInternalId",
            ]
            .into_iter()
            .any(changed)
                || (self.scopes.is_some() && changed("scopes"))
                || (self.logging.is_some() && changed("logging"))
                || (self.runtime_specification.is_some() && changed("runtimeSpecification"))
                || (self.build_specification.is_some() && changed("buildSpecification"))
            {
                return Ok(Err(ErrorType::DocumentUpdateConflict));
            }
            let fields = self.changes(&row, prepared);
            db.update_document("functions", row.id(), fields).await.map(Ok)
        }))
        .await?;
        result.map_err(Error::new)
    }

    fn changes(&self, row: &Document, prepared: &update::Prepared) -> Document {
        let mut fields = Document::empty();
        let selected = &prepared.selected;
        let provider = &prepared.provider;
        let description = self.description.clone().unwrap_or_else(|| row.string_or_empty("description"));
        let search = format!("{} {} {} {}", row.id(), self.name, description, selected.runtime);
        fields.put("name", self.name.as_str().into());
        fields.put("search", search.as_str().into());
        let unchanged = |key: &str| row.get(key) == prepared.function.get(key);
        for (key, requested, value) in [
            ("description", self.description.is_some(), &description),
            ("entrypoint", self.entrypoint.is_some(), &selected.entrypoint),
            ("commands", self.commands.is_some(), &selected.commands),
            ("framework", self.framework.is_some(), &selected.framework),
            ("providerBranch", present(&self.provider_branch), &provider.branch),
            ("providerRootDirectory", present(&self.provider_root_directory), &provider.root),
            ("runtimeSpecification", self.runtime_specification.is_some(), &prepared.runtime_specification),
            ("buildSpecification", self.build_specification.is_some(), &prepared.build_specification),
        ] {
            // PHP fills framework defaults and clears some disconnected VCS
            // values. Apply those implicit changes only to the original value.
            if requested || (unchanged(key) && row.string(key).as_ref() != Some(value)) {
                fields.put(key, value.as_str().into());
            }
        }
        let affects_live = ["entrypoint", "commands", "framework", "providerRootDirectory"];
        let live = if unchanged("name") && affects_live.into_iter().all(unchanged) {
            prepared.live
        } else {
            row.string("name").as_ref() == Some(&self.name)
                && affects_live
                    .into_iter()
                    .all(|key| !fields.has(key) || fields.string_or_empty(key) == row.string_or_empty(key))
        };
        fields.put("live", live.into());
        for (key, requested, values) in [
            ("execute", self.execute.is_some(), self.execute.as_deref().unwrap_or_default()),
            ("events", self.events.is_some(), self.events.as_deref().unwrap_or_default()),
            ("scopes", self.scopes.is_some(), prepared.scopes.as_slice()),
            ("providerBranches", self.provider_branches.is_some(), provider.branches.as_slice()),
            ("providerPaths", self.provider_paths.is_some(), provider.paths.as_slice()),
        ] {
            if requested || (!row.is_set(key) && unchanged(key)) {
                fields.put(key, strings(values));
            }
        }
        for (key, requested, value) in [
            ("enabled", self.enabled.is_some(), self.enabled.unwrap_or(true)),
            ("logging", self.logging.is_some(), prepared.logging),
            ("providerSilentMode", self.provider_silent_mode.is_some(), provider.silent),
            ("providerComments", self.provider_comments.is_some(), provider.comments),
            ("providerDeployments", self.provider_deployments.is_some(), provider.deployments),
            ("providerStatuses", self.provider_statuses.is_some(), provider.statuses),
        ] {
            if requested || (!row.is_set(key) && unchanged(key)) {
                fields.put(key, value.into());
            }
        }
        for (key, requested, default) in
            [("timeout", self.timeout, 15), ("deploymentRetention", self.deployment_retention, 0)]
        {
            if requested.is_some() || !row.is_set(key) {
                fields.put(key, Value::Int(requested.unwrap_or(default)));
            }
        }
        if self.schedule.is_some() || self.interval.is_some() || !row.is_set("schedule") || !row.is_set("interval") {
            let current = super::schedule::Schedule {
                cron: row.string_or_empty("schedule"),
                interval: row.get("interval").map(utopia_database::value::to_long).unwrap_or_default(),
            };
            // select() has already rejected conflicting request parameters.
            if let Some(schedule) = current.update(self.schedule.clone(), self.interval) {
                fields.put("schedule", schedule.cron.as_str().into());
                fields.put("interval", Value::Int(schedule.interval));
            }
        }
        if self.provider_repository_id.is_some() || row.string("providerRepositoryId") != provider.repository {
            fields.put("providerRepositoryId", documents::text(provider.repository.as_deref()));
        }
        if present(&self.installation_id)
            || !row.is_set("installationId")
            || (selected.installation.is_none() && present(&row.string_or_empty("installationId")))
        {
            let installation = selected.installation.as_ref();
            fields.put("installationId", installation.map_or("", Document::id).into());
            fields.put(
                "installationInternalId",
                installation.map_or(Value::Null, |v| documents::internal_id(&v.sequence_text())),
            );
        }
        fields
    }
}

fn owns_schedule(project: &appwrite_core::database::Project, function: &Document, row: &Document) -> bool {
    !row.is_empty()
        && !project.sequence.is_empty()
        && !function.sequence_text().is_empty()
        && !row.sequence_text().is_empty()
        && row.string_or_empty("region") == project.region
        && row.string_or_empty("projectId") == project.id
        && row.string_or_empty("projectInternalId") == project.sequence
        && row.string_or_empty("resourceType") == "function"
        && row.string_or_empty("resourceId") == function.id()
        && row.string_or_empty("resourceInternalId") == function.sequence_text()
}

fn check_identity(project: &Project, id: &str) -> Result<()> {
    if [project.region.as_str(), &project.id, &project.sequence, id].into_iter().any(str::is_empty) {
        return Err(Error::new(ErrorType::DocumentUpdateConflict));
    }
    Ok(())
}

/// Leave missing schedules to PHP before a project write. Only update
/// schedules linked to this incarnation by both ID and sequence.
async fn check_link(context: &mut ActionContext<'_>, platform: &Database, function: &Document) -> Result<()> {
    check_identity(context.project(), function.id())?;
    let id = function.string_or_empty("scheduleId");
    let sequence = function.string_or_empty("scheduleInternalId");
    if id.is_empty() || sequence.is_empty() {
        return Err(context.refuse(update::UpdateWork::ScheduleRepair));
    }
    let row = platform.authorization().skip(platform.get_document("schedules", &id, Vec::new(), true)).await?;
    if row.is_empty() {
        return Err(context.refuse(update::UpdateWork::ScheduleRepair));
    }
    if !owns_schedule(context.project(), function, &row) || row.sequence_text() != sequence {
        return Err(Error::new(ErrorType::ScheduleNotFound));
    }
    Ok(())
}

fn schedule_fields(project: &Project, function: &Document) -> utopia_database::Result<Document> {
    Document::from_pairs([
        ("projectInternalId", documents::internal_id(&project.sequence)),
        ("resourceUpdatedAt", datetime::now().as_str().into()),
        ("schedule", function.string_or_empty("schedule").as_str().into()),
        ("interval", function.get("interval").cloned().unwrap_or(Value::Int(0))),
    ])
}

async fn attach(project: &Project, db: &Database, platform: &Database, function: Document) -> Result<Document> {
    if function.sequence_text().is_empty() {
        return Err(Error::new(ErrorType::DocumentUpdateConflict));
    }
    let mut row = schedule_fields(project, &function)?;
    row.put("$id", utopia_database::id::unique()?.as_str().into());
    row.put("region", project.region.as_str().into());
    row.put("resourceType", "function".into());
    row.put("resourceId", function.id().into());
    row.put("resourceInternalId", documents::internal_id(&function.sequence_text()));
    row.put("projectId", project.id.as_str().into());
    row.put("active", false.into());
    let schedule = platform.authorization().skip(platform.create_document("schedules", row)).await?;
    // Like PHP, expose neither half of the link until the inactive row exists.
    let link = Document::from_pairs([
        ("scheduleId", schedule.id().into()),
        ("scheduleInternalId", documents::internal_id(&schedule.sequence_text())),
    ])?;
    let saved = db
        .with_transaction(|| async {
            let current = load_for_write(db, function.id()).await?;
            if current.is_empty()
                || current.sequence() != function.sequence()
                || !current.string_or_empty("scheduleId").is_empty()
                || !current.string_or_empty("scheduleInternalId").is_empty()
            {
                return Ok(None);
            }
            db.update_document("functions", current.id(), link.clone()).await.map(Some)
        })
        .await?;
    saved.ok_or_else(|| Error::new(ErrorType::DocumentUpdateConflict))
}

/// Lock project then platform. A late finisher must use the current committed
/// schedule and deployment, never the request snapshot it brought to the lock.
pub(super) async fn finish(
    project: &Project,
    db: &Database,
    platform: &Database,
    linked: Document,
) -> Result<Document> {
    let result = Box::pin(db.with_transaction(|| async {
        let latest = load_for_write(db, linked.id()).await?;
        if latest.is_empty()
            || latest.sequence() != linked.sequence()
            || latest.get("scheduleId") != linked.get("scheduleId")
            || latest.get("scheduleInternalId") != linked.get("scheduleInternalId")
        {
            return Ok(Err(ErrorType::DocumentUpdateConflict));
        }
        let id = latest.string_or_empty("scheduleId");
        let applied = platform
            .authorization()
            .skip(platform.with_transaction(|| async {
                let current = platform.get_document("schedules", &id, Vec::new(), true).await?;
                if !owns_schedule(project, &latest, &current)
                    || current.sequence_text() != latest.string_or_empty("scheduleInternalId")
                {
                    return Ok(false);
                }
                let mut changes = schedule_fields(project, &latest)?;
                let scheduled = present(&latest.string_or_empty("schedule"))
                    || latest.get("interval").is_some_and(|v| utopia_database::value::to_long(v) != 0);
                changes.put("active", Value::Bool(scheduled && present(&latest.string_or_empty("deploymentId"))));
                platform.update_document("schedules", &id, changes).await?;
                Ok(true)
            }))
            .await?;
        if !applied {
            return Ok(Err(ErrorType::ScheduleNotFound));
        }
        Ok(Ok(()))
    }))
    .await?;
    result.map_err(Error::new)?;
    Ok(linked)
}

// V16 computes schedule runs in PHP. Hand over before charging or writing.
fn check_format(context: &mut ActionContext<'_>) -> Result<()> {
    if context.render().before(1, 4, 0) {
        return Err(context.refuse(Unported::ScheduleRuns));
    }
    Ok(())
}

pub(super) fn response(context: &mut ActionContext<'_>, function: &Document) -> Result<Response> {
    context.event_param("functionId", function.id());
    model::render_one(context.render(), &FUNCTION, function, context.function_attributes())
}
