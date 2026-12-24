//! Storing a message, then handing it over: to the messaging worker's queue, or to the scheduler
//! through a schedule.

use php_std::datetime::{DateTime, TzInfo};
use serde_json::json;
use utopia_database::value::Array;
use utopia_database::{Database, Document, Kind as Failure, PermissionType, Query, Value, datetime};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Attributes, sequence_text};
use appwrite_core::database::unique_id;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

use super::files;
use crate::model::Message;

/// `MESSAGE_TYPE_*`: a message's `providerType`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Email,
    Sms,
    Push,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Sms => "sms",
            Self::Push => "push",
        }
    }

    fn wrong_target(self) -> ErrorType {
        match self {
            Self::Email => ErrorType::MessageTargetNotEmail,
            Self::Sms => ErrorType::MessageTargetNotSms,
            Self::Push => ErrorType::MessageTargetNotPush,
        }
    }
}

/// `Appwrite\Messaging\Status`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Draft,
    Scheduled,
    Processing,
    Sent,
    Failed,
}

impl Status {
    /// What a message becomes that is not to stay as it is.
    fn requested(draft: bool, scheduled: bool) -> Self {
        match (draft, scheduled) {
            (true, _) => Self::Draft,
            (false, true) => Self::Scheduled,
            (false, false) => Self::Processing,
        }
    }

    pub fn of(message: &Document) -> Option<Self> {
        let status = message.string("status")?;
        [Self::Draft, Self::Scheduled, Self::Processing, Self::Sent, Self::Failed]
            .into_iter()
            .find(|candidate| candidate.as_str() == status)
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Scheduled => "scheduled",
            Self::Processing => "processing",
            Self::Sent => "sent",
            Self::Failed => "failed",
        }
    }

    /// Why a message that a worker has taken can no longer change.
    fn taken(self) -> Option<ErrorType> {
        match self {
            Self::Draft | Self::Scheduled => None,
            Self::Processing => Some(ErrorType::MessageAlreadyProcessing),
            Self::Sent => Some(ErrorType::MessageAlreadySent),
            Self::Failed => Some(ErrorType::MessageAlreadyFailed),
        }
    }
}

/// `new \DateTime($text)` in seconds since 1970.
pub(super) fn time(text: &str) -> Option<i64> {
    DateTime::new(text.as_bytes(), None, &TzInfo::utc()).ok().map(|date| date.timestamp())
}

/// Whether the date `text` is over.
pub(super) fn is_past(text: &str) -> bool {
    let date = |text: &str| DateTime::new(text.as_bytes(), None, &TzInfo::utc()).ok();
    matches!((date(text), date("now")), (Some(date), Some(now)) if date < now)
}

pub(super) struct Recipients {
    pub topics: Vec<String>,
    pub users: Vec<String>,
    pub targets: Vec<String>,
}

pub(super) struct NewMessage {
    pub id: String,
    pub kind: Kind,
    pub recipients: Recipients,
    pub scheduled_at: Option<String>,
    status: Status,
}

impl NewMessage {
    /// `others` is whether it has recipients besides `recipients`. A draft needs none yet.
    pub fn new(
        id: String,
        kind: Kind,
        recipients: Recipients,
        others: bool,
        draft: bool,
        scheduled_at: Option<String>,
    ) -> Result<Self> {
        // Resolve unique() once, outside transaction retries.
        let id = if id == "unique()" { unique_id() } else { id };
        let status = Status::requested(draft, scheduled_at.is_some());
        let Recipients { topics, users, targets } = &recipients;
        if status != Status::Draft && !others && topics.is_empty() && users.is_empty() && targets.is_empty() {
            return Err(Error::new(ErrorType::MessageMissingTarget));
        }
        Ok(Self { id, kind, recipients, scheduled_at, status })
    }

    /// Every one of `targets` is a target of the message's kind, and named once.
    pub async fn check_targets(&self, db: &Database, targets: Vec<String>) -> Result<()> {
        if targets.is_empty() {
            return Ok(());
        }
        let count = targets.len();
        let queries = vec![
            Query::equal("$id", targets),
            Query::equal("providerType", [self.kind.as_str()]),
            Query::limit(count as i64),
        ];
        if db.find("targets", queries, PermissionType::Read).await?.len() != count {
            return Err(Error::new(self.kind.wrong_target()));
        }
        Ok(())
    }

    /// Stores the message, then queues or schedules it.
    pub async fn create(self, context: &mut ActionContext<'_>, db: &Database, data: Array) -> Result<Response> {
        let mut row = Document::default();
        row.put("$id", Value::from(self.id.as_str()));
        row.put("providerType", Value::from(self.kind.as_str()));
        row.put("topics", documents::strings(&self.recipients.topics));
        row.put("users", documents::strings(&self.recipients.users));
        row.put("targets", documents::strings(&self.recipients.targets));
        row.put("scheduledAt", documents::text(self.scheduled_at.as_deref()));
        row.put("data", Value::Array(data));
        row.put("status", Value::from(self.status.as_str()));

        context.commit();
        let message = match db.create_document("messages", row).await {
            Err(error) if error.is_a(Failure::Duplicate) => return Err(Error::new(ErrorType::MessageAlreadyExists)),
            result => result?,
        };
        if self.status == Status::Processing {
            enqueue(context, message.id()).await?;
        }
        if self.status == Status::Scheduled {
            let mut updates = Document::default();
            updates.put("scheduleId", schedule(context, &message, self.scheduled_at.as_deref(), true).await?);
            db.update_document("messages", message.id(), updates).await?;
        }
        context.event_param("messageId", message.id());

        Ok(context.created(&Message::from(&message).for_reader(context)?))
    }
}

/// What an update sends of the parts every kind of message has.
pub(super) struct Changes {
    pub topics: Option<Vec<String>>,
    pub users: Option<Vec<String>>,
    pub targets: Option<Vec<String>>,
    pub draft: Option<bool>,
    pub scheduled_at: Option<String>,
}

/// A stored message and the changes it may take.
pub(super) struct Revision {
    message: Document,
    changes: Changes,
    /// `None` for a stored status this version does not know.
    status: Option<Status>,
    stored_at: Option<String>,
}

impl Revision {
    /// Refuses what may not change. `attachments` and `emails` are an email's, when sent.
    pub async fn load(
        context: &ActionContext<'_>,
        db: &Database,
        id: &str,
        kind: Kind,
        changes: Changes,
        attachments: Option<&[String]>,
        emails: Option<&[String]>,
    ) -> Result<Self> {
        let message = db.get_document("messages", id, Vec::new(), false).await?;
        // Another kind's route would pass by the checks of this message's own.
        if message.is_empty() || message.string_or_empty("providerType") != kind.as_str() {
            return Err(Error::new(ErrorType::MessageNotFound));
        }
        let data = fields(&message);
        if attachments.map_or_else(|| filled(data.get_str("attachments")), |files| !files.is_empty()) {
            files::authorize(context, "Attachments require the files.read scope.")?;
        }

        let stored = Status::of(&message);
        let status = match (changes.draft, &changes.scheduled_at) {
            (None, None) => stored,
            (draft, scheduled_at) => Some(Status::requested(draft == Some(true), scheduled_at.is_some())),
        };
        let kept = |sent: &Option<Vec<String>>, key: &str| match sent {
            Some(ids) => !ids.is_empty(),
            None => !message.strings(key).is_empty(),
        };
        let named = kept(&changes.topics, "topics")
            || kept(&changes.users, "users")
            || kept(&changes.targets, "targets")
            || kind == Kind::Email
                && emails.map_or_else(|| filled(data.get_str("emails")), |emails| !emails.is_empty());
        if status != Some(Status::Draft) && !named {
            return Err(Error::new(ErrorType::MessageMissingTarget));
        }
        if let Some(reason) = stored.and_then(Status::taken) {
            return Err(Error::new(reason));
        }
        let stored_at = message.string("scheduledAt");
        if status == Some(Status::Scheduled) && changes.scheduled_at.is_none() && stored_at.is_none() {
            return Err(Error::new(ErrorType::MessageMissingSchedule));
        }
        // A draft's date is only a suggestion until it is scheduled.
        if stored != Some(Status::Draft) && stored_at.as_deref().is_some_and(is_past) {
            return Err(Error::new(ErrorType::MessageAlreadyScheduled));
        }
        Ok(Self { message, changes, status, stored_at })
    }

    /// The stored `data`, for the fields the update sends.
    pub fn data(&self) -> Array {
        fields(&self.message)
    }

    /// When the message goes out, `None` for at once.
    pub fn scheduled_at(&self) -> Option<&str> {
        self.changes.scheduled_at.as_deref().or(self.stored_at.as_deref())
    }

    /// Stores the changes, unless a worker took the message meanwhile, then queues it if it is to go
    /// out at once. Its schedule changes first: a scheduled message without one would never go out.
    pub async fn save(self, context: &mut ActionContext<'_>, db: &Database, data: Array) -> Result<Response> {
        let mut updates = Document::default();
        for (key, ids) in
            [("topics", &self.changes.topics), ("users", &self.changes.users), ("targets", &self.changes.targets)]
        {
            if let Some(ids) = ids {
                updates.put(key, documents::strings(ids));
            }
        }
        if let Some(scheduled_at) = &self.changes.scheduled_at {
            updates.put("scheduledAt", Value::from(scheduled_at.as_str()));
        }
        if let Some(status) = self.status {
            updates.put("status", Value::from(status.as_str()));
        }
        updates.put("data", Value::Array(data));

        if let Some(schedule_id) = self.reschedule(context).await? {
            updates.put("scheduleId", schedule_id);
        }
        let message = unclaimed(db, self.message.id(), updates).await?;
        if self.status == Some(Status::Processing) {
            enqueue(context, message.id()).await?;
        }
        context.event_param("messageId", message.id());

        Ok(context.ok(&Message::from(&message).for_reader(context)?))
    }

    /// Moves the message's schedule. The ID of one that had to be created.
    async fn reschedule(&self, context: &mut ActionContext<'_>) -> Result<Option<Value>> {
        let active = self.status == Some(Status::Scheduled);
        let schedule_id = self.message.string("scheduleId");
        // A draft created with a date has no schedule yet.
        let (Some(_), Some(schedule_id)) = (&self.stored_at, schedule_id) else {
            context.commit();
            return match self.scheduled_at() {
                Some(date) => schedule(context, &self.message, Some(date), active).await.map(Some),
                None => Ok(None),
            };
        };
        let platform = context.platform_db()?;
        let stored = platform.get_document("schedules", &schedule_id, Vec::new(), false).await?;
        if stored.is_empty() {
            return Err(Error::new(ErrorType::ScheduleNotFound));
        }
        let mut updates = Document::default();
        updates.put("projectInternalId", documents::internal_id(&context.project().sequence));
        updates.put("resourceUpdatedAt", Value::from(datetime::now().as_str()));
        updates.put("active", Value::Bool(active));
        if let Some(date) = &self.changes.scheduled_at {
            updates.put("schedule", Value::from(date.as_str()));
        }
        context.commit();
        platform.update_document("schedules", stored.id(), updates).await?;
        Ok(None)
    }
}

fn fields(message: &Document) -> Array {
    match message.get("data") {
        Some(Value::Array(data)) => data.clone(),
        _ => Array::new(),
    }
}

fn filled(value: Option<&Value>) -> bool {
    value.is_some_and(Value::truthy)
}

/// `Messages\Action::saveUnclaimed()`: the row is locked, so a worker takes the message before or
/// after this, never between.
async fn unclaimed(db: &Database, id: &str, updates: Document) -> Result<Document> {
    let saved = Box::pin(db.with_transaction(|| {
        let updates = updates.clone();
        Box::pin(async move {
            let current = db.get_document("messages", id, Vec::new(), true).await?;
            if current.is_empty() {
                return Ok(Err(ErrorType::MessageNotFound));
            }
            // Not an error of the transaction, which would run again.
            if let Some(reason) = Status::of(&current).and_then(Status::taken) {
                return Ok(Err(reason));
            }
            db.update_document("messages", id, updates).await.map(Ok)
        })
    }))
    .await?;
    saved.map_err(Error::new)
}

/// Creates the schedule the scheduler sends `message` by. Its ID.
async fn schedule(context: &ActionContext<'_>, message: &Document, date: Option<&str>, active: bool) -> Result<Value> {
    let project = context.project();
    let mut row = Document::default();
    row.put("region", Value::from(project.region.as_str()));
    row.put("resourceType", Value::from("message"));
    row.put("resourceId", Value::from(message.id()));
    row.put("resourceInternalId", documents::internal_id(&sequence_text(message)));
    row.put("resourceUpdatedAt", Value::from(datetime::now().as_str()));
    row.put("projectId", Value::from(project.id.as_str()));
    row.put("projectInternalId", documents::internal_id(&project.sequence));
    row.put("schedule", documents::text(date));
    row.put("active", Value::Bool(active));
    let schedule = context.platform_db()?.create_document("schedules", row).await?;
    Ok(Value::from(schedule.id()))
}

/// Hands the message to the messaging worker. The publisher repeats a job under the same job ID.
/// After that the queue may still hold it, so the message stays: sent again under its ID it is a
/// 409, never a second delivery.
async fn enqueue(context: &ActionContext<'_>, message_id: &str) -> Result<()> {
    let job = json!({
        "type": "external",
        "project": context.project().message_payload(),
        "messageId": message_id,
        "message": null,
        "recipients": null,
        "providerType": null,
    });
    let queue = &context.config().queue_messaging;
    context.publisher().publish_value(queue, job).await.map_err(|error| {
        tracing::error!(error, project = context.project().id, message = message_id, "Message not queued");
        Error::with_message(
            ErrorType::GeneralServiceUnavailable,
            "The message was saved, but could not be confirmed as queued for delivery.",
        )
    })
}
