//! Every refusal of the Storage reads, with PHP's status and error body:
//! `type`, `code` and `message`. Cloud's shadow compares only the reads PHP
//! answers with a 2xx, so these are what pins the error paths. The messages
//! are PHP's: `app/config/errors.php`, the `api` init hook's scope check, the
//! `UID`, `Text` and `Boolean` validators, `Authorization::getDescription()`
//! and each action's own, cited by file and line under
//! `src/Appwrite/Platform/Modules/Storage/Http/Buckets/`.

mod support;

use support::{ADA, Answer, get, key, query, remove_databases, serving};

/// `(status, type, code, message)` of an error.
fn error(answer: &Answer) -> (u16, &str, i64, &str) {
    (
        answer.status,
        answer.kind(),
        answer.body["code"].as_i64().unwrap_or_default(),
        answer.body["message"].as_str().unwrap_or_default(),
    )
}

const BUCKET_NOT_FOUND: (u16, &str, i64, &str) =
    (404, "storage_bucket_not_found", 404, "Storage bucket with the requested ID could not be found.");
const FILE_NOT_FOUND: (u16, &str, i64, &str) =
    (404, "storage_file_not_found", 404, "The requested file could not be found.");

/// No session, and a key without the route's scope, whose actor is the
/// key's application user (`app.<project>@service.<hostname>`).
#[utopia_async::test]
async fn no_credentials_and_a_missing_scope() {
    let platform = serving("refusal-scope").await;
    let teams_only = key(&["teams.read"]);
    for (target, scope) in [
        ("/v1/storage/buckets", "buckets.read"),
        ("/v1/storage/buckets/public", "buckets.read"),
        ("/v1/storage/buckets/public/files", "files.read"),
        ("/v1/storage/buckets/public/files/a", "files.read"),
    ] {
        // A guest holds `files.read` (`app/config/roles.php`), but not `buckets.read`.
        if scope == "buckets.read" {
            let guest = get(&platform, target, &[]).await;
            let message = format!("User (role: guests) missing scopes ([\"{scope}\"])");
            assert_eq!(error(&guest), (401, "general_unauthorized_scope", 401, message.as_str()), "{target}");
        }
        let answer = get(&platform, target, &[("x-appwrite-key", &teams_only)]).await;
        let message = format!("app.p1@service.localhost (role: applications) missing scopes ([\"{scope}\"])");
        assert_eq!(error(&answer), (401, "general_unauthorized_scope", 401, message.as_str()), "{target}");
    }
    remove_databases("refusal-scope");
}

/// `Buckets/Get.php:60-62`, `Files/Get.php:73-75` and `Files/XList.php:88-90`:
/// a missing bucket, and a disabled one for a caller that is neither a key
/// nor privileged.
#[utopia_async::test]
async fn a_bucket_not_found() {
    let platform = serving("refusal-bucket").await;
    let read = key(&["buckets.read"]);
    let missing = get(&platform, "/v1/storage/buckets/missing", &[("x-appwrite-key", &read)]).await;
    assert_eq!(error(&missing), BUCKET_NOT_FOUND);
    for target in [
        "/v1/storage/buckets/missing/files",
        "/v1/storage/buckets/missing/files/a",
        "/v1/storage/buckets/disabled/files",
        "/v1/storage/buckets/disabled/files/d",
    ] {
        assert_eq!(error(&get(&platform, target, &[ADA]).await), BUCKET_NOT_FOUND, "{target}");
    }
    // A guest is refused the same way: the bucket is looked up before its permissions.
    assert_eq!(error(&get(&platform, "/v1/storage/buckets/disabled/files", &[]).await), BUCKET_NOT_FOUND);
    remove_databases("refusal-bucket");
}

/// `Files/Get.php:77-81` and `Files/XList.php:92-96`: a bucket without file
/// security the caller may not read, with `Authorization::getDescription()`
/// as the message.
#[utopia_async::test]
async fn a_bucket_the_caller_may_not_read() {
    let platform = serving("refusal-unauthorized").await;
    for target in ["/v1/storage/buckets/closed/files", "/v1/storage/buckets/closed/files/c"] {
        assert_eq!(
            error(&get(&platform, target, &[ADA]).await),
            (401, "user_unauthorized", 401, "No permissions provided for action 'read'"),
            "{target}"
        );
    }
    remove_databases("refusal-unauthorized");
}

/// `Files/Get.php:89-91`: a file that does not exist, or that file security
/// hides from the caller.
#[utopia_async::test]
async fn a_file_not_found() {
    let platform = serving("refusal-file").await;
    for target in ["/v1/storage/buckets/public/files/missing", "/v1/storage/buckets/secure/files/theirs"] {
        assert_eq!(error(&get(&platform, target, &[ADA]).await), FILE_NOT_FOUND, "{target}");
    }
    remove_databases("refusal-file");
}

/// The parameters' validators, in declaration order: `UID`
/// (`Buckets/Get.php:47`, `Files/Get.php:51-52`, `Files/XList.php:60`),
/// `Queries\Buckets` and `Queries\Files`, `Text(256)` and `Boolean(true)`.
#[utopia_async::test]
async fn invalid_parameters() {
    let platform = serving("refusal-params").await;
    let read = key(&["buckets.read", "files.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];
    let uid = "UID must contain at most 36 chars. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a leading period, hyphen, or underscore";
    let long = "a".repeat(37);
    for (target, param) in [
        (format!("/v1/storage/buckets/{long}"), "bucketId"),
        (format!("/v1/storage/buckets/{long}/files"), "bucketId"),
        (format!("/v1/storage/buckets/{long}/files/a"), "bucketId"),
        ("/v1/storage/buckets/_public/files/a".to_owned(), "bucketId"),
        (format!("/v1/storage/buckets/public/files/{long}"), "fileId"),
        // The bucket is validated before the file.
        (format!("/v1/storage/buckets/{long}/files/{long}"), "bucketId"),
    ] {
        let message = format!("Invalid `{param}` param: {uid}");
        assert_eq!(
            error(&get(&platform, &target, &with_key).await),
            (400, "general_argument_invalid", 400, message.as_str()),
            "{target}"
        );
    }

    for list in ["/v1/storage/buckets", "/v1/storage/buckets/public/files"] {
        let unknown = query(r#"{"method":"equal","attribute":"secret","values":["x"]}"#);
        assert_eq!(
            error(&get(&platform, &format!("{list}?{unknown}"), &with_key).await),
            (
                400,
                "general_argument_invalid",
                400,
                "Invalid `queries` param: Invalid query: Attribute not found in schema: secret"
            ),
            "{list}"
        );
        let select = query(r#"{"method":"select","values":["name"]}"#);
        assert_eq!(
            error(&get(&platform, &format!("{list}?{select}"), &with_key).await),
            (400, "general_argument_invalid", 400, "Invalid `queries` param: Invalid query method: select"),
            "{list}"
        );
        let search = "x".repeat(257);
        assert_eq!(
            error(&get(&platform, &format!("{list}?search={search}"), &with_key).await),
            (
                400,
                "general_argument_invalid",
                400,
                "Invalid `search` param: Value must be a valid string and at least 1 chars and no longer than 256 chars"
            ),
            "{list}"
        );
        assert_eq!(
            error(&get(&platform, &format!("{list}?total=maybe"), &with_key).await),
            (400, "general_argument_invalid", 400, "Invalid `total` param: Value must be a valid boolean"),
            "{list}"
        );
    }
    // `Queries\Files` takes no bucket attribute, and the queries are validated
    // before the bucket is looked up.
    let enabled = query(r#"{"method":"equal","attribute":"enabled","values":[true]}"#);
    let answer = get(&platform, &format!("/v1/storage/buckets/missing/files?{enabled}"), &with_key).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"));
    remove_databases("refusal-params");
}

/// `Buckets/XList.php:90-92` and `Files/XList.php:125-127`: a cursor that is
/// not found.
#[utopia_async::test]
async fn a_cursor_not_found() {
    let platform = serving("refusal-cursor").await;
    let read = key(&["buckets.read", "files.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];
    for (list, label) in [("/v1/storage/buckets", "Bucket"), ("/v1/storage/buckets/public/files", "File")] {
        let cursor = query(r#"{"method":"cursorAfter","values":["missing"]}"#);
        let message = format!("{label} 'missing' for the 'cursor' value not found.");
        assert_eq!(
            error(&get(&platform, &format!("{list}?{cursor}"), &with_key).await),
            (400, "general_cursor_not_found", 400, message.as_str()),
            "{list}"
        );
    }
    remove_databases("refusal-cursor");
}
