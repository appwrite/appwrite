//! Records when a project was last active, matching
//! `Appwrite\Platform\Tasks\ScheduleMessages::updateProjectAccess()`.

use std::collections::HashMap;
use std::sync::Mutex;

use time::{Duration, OffsetDateTime};
use utopia_database::datetime::Timestamp;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Value};

use crate::db::ProjectRecord;

/// Matches `APP_PROJECT_ACCESS` in `app/init/constants.php`.
pub const PROJECT_ACCESS: Duration = Duration::hours(24);

/// Keeps `projects.accessedAt` within [`PROJECT_ACCESS`] of the last message sent.
///
/// The scheduler holds a project for as long as it has a message waiting, so the `accessedAt` it
/// loaded can be weeks old. PHP takes a lock to keep that from repeating a write; here the stored
/// value is read again first, and the stamp remembered.
pub struct ProjectAccess {
    platform: Database,
    stamps: Mutex<HashMap<String, OffsetDateTime>>,
}

impl ProjectAccess {
    /// Records access in `platform`.
    pub fn new(platform: Database) -> Self {
        Self { platform, stamps: Mutex::new(HashMap::new()) }
    }

    /// Records that `project` was active at `now`. Returns whether it wrote.
    pub async fn touch(&self, project: &ProjectRecord, now: OffsetDateTime) -> Result<bool, String> {
        if project.id.is_empty() || project.id == "console" {
            return Ok(false);
        }
        let known = self
            .stamps
            .lock()
            .unwrap()
            .get(&project.id)
            .copied()
            .or_else(|| Timestamp::parse(&project.accessed_at).map(Into::into));
        if is_recent(known, now, PROJECT_ACCESS) {
            return Ok(false);
        }

        let (stamp, written) =
            match touch_document(&self.platform, "projects", &project.id, now, PROJECT_ACCESS).await? {
                Touch::Missing => return Ok(false),
                Touch::Recent(stamp) => (stamp, false),
                Touch::Written => (now, true),
            };
        let mut stamps = self.stamps.lock().unwrap();
        stamps.retain(|_, stamp| is_recent(Some(*stamp), now, PROJECT_ACCESS));
        stamps.insert(project.id.clone(), stamp);
        Ok(written)
    }
}

/// What [`touch_document`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// The document does not exist.
    Missing,
    /// Its `accessedAt` was already within the interval.
    Recent(OffsetDateTime),
    /// Its `accessedAt` was set to now.
    Written,
}

/// Sets `accessedAt` of a platform document to `now` unless it is within `interval` of it.
pub async fn touch_document(
    platform: &Database,
    collection: &str,
    id: &str,
    now: OffsetDateTime,
    interval: Duration,
) -> Result<Touch, String> {
    let document = platform
        .get_document(collection, id, Vec::new(), false)
        .await
        .map_err(|error| format!("{collection} access lookup failed: {error}"))?;
    if document.is_empty() {
        return Ok(Touch::Missing);
    }
    let stored =
        document.get("accessedAt").map(to_text).and_then(|raw| Timestamp::parse(&raw)).map(OffsetDateTime::from);
    if let Some(stamp) = stored.filter(|stamp| is_recent(Some(*stamp), now, interval)) {
        return Ok(Touch::Recent(stamp));
    }

    let mut changes = Document::empty();
    changes.put("accessedAt", Value::from(Timestamp::from(now)));
    platform
        .update_document(collection, id, changes)
        .await
        .map_err(|error| format!("{collection} access update failed: {error}"))?;
    Ok(Touch::Written)
}

fn is_recent(stamp: Option<OffsetDateTime>, now: OffsetDateTime, interval: Duration) -> bool {
    stamp.is_some_and(|stamp| now - stamp <= interval)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use time::Duration;
    use time::macros::datetime;
    use utopia_cache::Cache;
    use utopia_database::adapter::memory::Memory;
    use utopia_database::attribute::Attribute;
    use utopia_database::collection::Collection;
    use utopia_database::datetime::Timestamp;
    use utopia_database::filter::Callback;
    use utopia_database::value::{Array, to_text};
    use utopia_database::{Authorization, Database, Document, Value};

    use super::ProjectAccess;
    use crate::db::{ProjectRecord, configure_database};

    #[tokio::test]
    async fn stamps_a_project_once_a_day_and_keeps_its_encrypted_attributes() {
        let adapter = Arc::new(Memory::new());
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None)));
        let sealed =
            Callback::new("encrypt", |value| Ok(Value::from(format!("sealed:{}", to_text(&value)).as_str())), Ok);
        let seeder = Database::with_filters(adapter.clone(), cache.clone(), vec![Arc::new(sealed)]).unwrap();
        seeder.set_database("appwrite").set_namespace("_console");
        seeder.set_authorization(Arc::new(Authorization::new(false)));
        seeder.create(None).await.unwrap();
        let attributes = vec![Attribute::datetime("accessedAt"), Attribute::string("secret", 256).filters(["encrypt"])];
        let projects =
            Collection::create("projects", "projects", attributes, Vec::new(), None, false, Array::new()).unwrap();
        seeder.create_collection(projects).await.unwrap();
        let mut project = Document::empty();
        project.put("$id", Value::from("p1"));
        project.put("accessedAt", Value::from("2026-12-01T00:00:00.000+00:00"));
        project.put("secret", Value::from("key"));
        seeder.create_document("projects", project).await.unwrap();

        let platform = Database::new(adapter, cache);
        configure_database(&platform, "_console", "console DB").unwrap();
        let stored = async || {
            let doc = platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
            (
                time::OffsetDateTime::from(Timestamp::parse(&to_text(doc.get("accessedAt").unwrap())).unwrap()),
                to_text(doc.get("secret").unwrap()),
            )
        };
        let access = ProjectAccess::new(platform.clone());
        let record = ProjectRecord {
            id: "p1".to_owned(),
            accessed_at: "2026-12-01T00:00:00.000+00:00".to_owned(),
            ..ProjectRecord::default()
        };
        let now = datetime!(2026-12-20 12:00:00 UTC);

        assert!(access.touch(&record, now).await.unwrap());
        assert_eq!(stored().await, (now, "sealed:key".to_owned()));

        // The record still carries the old stamp, but the project was just written.
        assert!(!access.touch(&record, now + Duration::hours(1)).await.unwrap());
        // A second scheduler holding the same stale record finds the stored stamp.
        assert!(!ProjectAccess::new(platform.clone()).touch(&record, now + Duration::hours(1)).await.unwrap());
        assert_eq!(stored().await.0, now);

        let next = now + Duration::hours(25);
        assert!(access.touch(&record, next).await.unwrap());
        assert_eq!(stored().await, (next, "sealed:key".to_owned()));

        for id in ["console", "gone", ""] {
            let record = ProjectRecord { id: id.to_owned(), ..ProjectRecord::default() };
            assert!(!access.touch(&record, now).await.unwrap(), "{id}");
        }
    }
}
