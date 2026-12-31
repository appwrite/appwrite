//! What a console user has already seen, such as changelog entries, kept inside their
//! preferences (`src/Appwrite/Console/Receipts.php`).

use php_std::json::{self, Flags};
use utopia_database::value::{ArrayKey, Ext, KeyRef, to_text};
use utopia_database::{Array, Database, Document, Value};

use appwrite_core::{Error, Result};

const KEY: &str = "console.receipts";
const PREFS_BYTES: usize = 65535;

/// The IDs recorded under each type, oldest first.
type Groups = Vec<(ArrayKey, Vec<Value>)>;

/// `Receipts::TYPES`.
pub(crate) const TYPES: &[&str] = &["changelog"];

/// `Receipts::record()`: adds the IDs not seen yet under `kind`, which then has the first claim
/// on the space, and answers the IDs kept. The row stays locked from the read to the write.
///
/// The inner error refuses the request.
pub(crate) async fn record(
    db: &Database,
    id: &str,
    kind: &str,
    ids: &[String],
) -> utopia_database::Result<Result<Vec<String>>> {
    Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let id = id.to_owned();
        let kind = kind.to_owned();
        let ids = ids.to_vec();
        Box::pin(async move {
            let user = db.get_document("users", &id, Vec::new(), true).await?;
            let mut groups = groups(&user);
            let key = ArrayKey::from(kind.as_str());
            let mut seen = take(&mut groups, &key);
            let stored = seen.len();
            for id in ids {
                if seen.iter().all(|seen| to_text(seen) != id) {
                    seen.push(Value::from(id.as_str()));
                }
            }
            if seen.len() == stored {
                return Ok(Ok(seen.iter().map(to_text).collect()));
            }

            groups.insert(0, (key.clone(), seen));
            let prefs = match user.get("prefs") {
                Some(Value::Array(prefs)) => prefs.clone(),
                Some(Value::Ext(Ext::Document(prefs))) => prefs.array_copy(),
                _ => Array::new(),
            };
            let prefs = match with_receipts(prefs, groups) {
                Ok(prefs) => prefs,
                Err(error) => return Ok(Err(Error::internal(error.to_string()))),
            };
            let mut updates = Document::default();
            updates.put("prefs", Value::Array(prefs));
            let saved = db.update_document("users", &id, updates).await?;
            Ok(Ok(take(&mut self::groups(&saved), &key).iter().map(to_text).collect()))
        })
    }))
    .await
}

fn take(groups: &mut Groups, key: &ArrayKey) -> Vec<Value> {
    match groups.iter().position(|(kind, _)| kind == key) {
        Some(index) => groups.remove(index).1,
        None => Vec::new(),
    }
}

/// `Receipts::replacePrefs()`: replaces the user's preferences, but keeps the stored receipts
/// whatever the request sent. The row stays locked from the read to the write, so receipts
/// recorded meanwhile are not lost.
///
/// The inner error refuses the request.
pub(crate) async fn replace_prefs(db: &Database, id: &str, prefs: &Array) -> utopia_database::Result<Result<Document>> {
    Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let id = id.to_owned();
        let prefs = prefs.clone();
        Box::pin(async move {
            let user = db.get_document("users", &id, Vec::new(), true).await?;
            let prefs = match with_receipts(prefs, groups(&user)) {
                Ok(prefs) => prefs,
                Err(error) => return Ok(Err(Error::internal(error.to_string()))),
            };
            let mut updates = Document::default();
            updates.put("prefs", Value::Array(prefs));
            db.update_document("users", &id, updates).await.map(Ok)
        })
    }))
    .await
}

fn groups(user: &Document) -> Groups {
    let stored = match user.get("prefs") {
        Some(Value::Array(prefs)) => prefs.get_str(KEY),
        // Preferences with an `$id` are read back as a document.
        Some(Value::Ext(Ext::Document(prefs))) => prefs.get(KEY),
        _ => None,
    };
    let Some(Value::Array(types)) = stored else {
        return Groups::new();
    };
    types
        .iter()
        .filter_map(|(kind, ids)| match (kind, ids) {
            (KeyRef::Str(_), Value::Array(ids)) => {
                Some((kind.to_owned(), ids.values().filter(|id| matches!(id, Value::Str(_))).cloned().collect()))
            }
            _ => None,
        })
        .collect()
}

/// `Receipts::withReceipts()`: the settings take priority. Within each type, the newest IDs
/// that fit are kept.
fn with_receipts(mut prefs: Array, groups: Groups) -> std::result::Result<Array, json::Error> {
    let key = ArrayKey::from(KEY);
    prefs.remove(&key);
    let mut empty = prefs.clone();
    empty.set(key.clone(), Value::Array(Array::new()));
    let mut bytes = size(&Value::Array(empty))?;

    let mut kept = Array::new();
    for (kind, ids) in groups {
        let name = match &kind {
            ArrayKey::Str(name) => Value::Str(name.clone()),
            ArrayKey::Int(index) => Value::Int(*index),
        };
        // The object already has its two braces: this is the key, the colon, the array's
        // brackets and the separator.
        let mut group_bytes = size(&name)? + 3 + usize::from(!kept.is_empty());
        let mut count = 0;
        for id in ids.iter().rev() {
            let id_bytes = size(id)? + usize::from(count > 0);
            if bytes + group_bytes + id_bytes > PREFS_BYTES {
                break;
            }
            group_bytes += id_bytes;
            count += 1;
        }
        if count > 0 {
            kept.set(kind, Value::Array(Array::from_list(ids[ids.len() - count..].to_vec())));
            bytes += group_bytes;
        }
    }
    if !kept.is_empty() {
        prefs.set(key, Value::Array(kept));
    }
    Ok(prefs)
}

/// `strlen(json_encode($value))`.
fn size(value: &Value) -> std::result::Result<usize, json::Error> {
    json::encode(value, Flags::NONE, json::DEFAULT_DEPTH).map(|text| text.len())
}
