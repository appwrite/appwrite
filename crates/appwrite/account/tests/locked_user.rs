//! The account changes while a request that proved a password is still working: the routes that
//! then write a credential check the account again under its lock (`LockedUser::lockUser()`).

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, User};
use appwrite_core::platform::{BoxFuture, Context, Hooks};
use serde_json::{Value as Json, json};
use support::{ADA, Commands, fake_redis, platform_with, pools, refused, remove_databases, seed, send_json};
use utopia_cache::Memory;
use utopia_database::{Database, Document, Query, Value};

/// md5 of `password123` and of `adminpassword`: cheap, and due a re-hash at sign-in.
const OLD: &str = "482c811da5d5b4bc6d497ffa98491e38";
const RESET: &str = "e3274be5c857fb42ab72d786e281b4b8";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Nothing,
    Blocked,
    Reset,
    /// Another sign-in stored the same password under a newer hash.
    Rehashed,
    Deleted,
}

/// Changes the account once the request has verified its password.
struct Meanwhile {
    db: Database,
    change: Mutex<Option<Change>>,
}

fn fields(fields: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    for (key, value) in fields {
        document.put(*key, value.clone());
    }
    document
}

fn password(hash: &str, algorithm: &str) -> Document {
    fields(&[
        ("password", Value::from(hash)),
        ("hash", Value::from(algorithm)),
        ("hashOptions", Value::from("{}")),
        ("passwordUpdate", Value::from("2024-01-01T00:00:00.000+00:00")),
    ])
}

impl Hooks for Meanwhile {
    fn password_validator<'a>(
        &'a self,
        _: &'a Context,
        _: &'a str,
        _: Option<&'a User>,
    ) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let change = self.change.lock().unwrap().take();
            let updates = match change {
                None | Some(Change::Nothing) => return Ok(()),
                Some(Change::Deleted) => {
                    self.db.delete_document("users", "u1").await?;
                    return Ok(());
                }
                Some(Change::Blocked) => fields(&[("status", Value::Bool(false))]),
                Some(Change::Reset) => password(RESET, "md5"),
                Some(Change::Rehashed) => password(&proofs::hash_password("password123".to_owned()).await?, "argon2"),
            };
            self.db.update_document("users", "u1", updates).await?;
            Ok(())
        })
    }
}

/// The route, its body, whether the account already has a password, and the answer of a request
/// that nothing gets in the way of.
fn requests() -> Vec<(&'static str, &'static str, Json, bool, u16)> {
    let email = json!({"email": "new@example.com", "password": "password123"});
    let phone = json!({"phone": "+15550000002", "password": "password123"});
    vec![
        ("PATCH", "/v1/account/email", email.clone(), true, 200),
        ("PATCH", "/v1/account/email", email, false, 200),
        ("PATCH", "/v1/account/phone", phone.clone(), true, 200),
        ("PATCH", "/v1/account/phone", phone, false, 200),
        ("PATCH", "/v1/account/password", json!({"password": "newpassword", "oldPassword": "password123"}), true, 200),
        (
            "POST",
            "/v1/account/sessions/email",
            json!({"email": "ada@example.com", "password": "password123"}),
            true,
            201,
        ),
    ]
}

#[utopia_async::test]
async fn an_account_changed_meanwhile_is_checked_again() {
    for (method, route, body, has_password, accepted) in requests() {
        let pools = pools("locked-user").await;
        let (_, db) = seed(&pools, "{}").await;
        let user = db.find_one("users", vec![Query::equal("$id", ["u1"])]).await.unwrap();
        for change in [Change::Blocked, Change::Reset, Change::Nothing, Change::Rehashed, Change::Deleted] {
            let case = format!("{method} {route}, has a password: {has_password}, {change:?}");
            let mut before = if has_password {
                password(OLD, "md5")
            } else {
                fields(&[("password", Value::Null), ("passwordUpdate", Value::Null)])
            };
            for key in ["status", "email", "phone"] {
                before.put(key, user.get(key).cloned().unwrap_or(Value::Null));
            }
            db.update_document("users", "u1", before).await.unwrap();
            let hooks = Arc::new(Meanwhile { db: db.clone(), change: Mutex::new(Some(change)) });
            let redis = fake_redis(Commands::default());
            let platform = platform_with(&pools, Arc::new(Memory::new()), redis, None, "self-hosted", hooks.clone())
                .await
                .module(&appwrite_account::Account);

            let signed_in: &[_] = if method == "POST" { &[] } else { &[ADA] };
            let answer = send_json(&platform, method, route, signed_in, Some(&body)).await;
            assert!(hooks.change.lock().unwrap().is_none(), "{case}: the account never changed: {}", answer.body);

            let stored = db.find_one("users", vec![Query::equal("$id", ["u1"])]).await.unwrap();
            let expected = match change {
                Change::Blocked => Some((403, "user_blocked")),
                Change::Reset => Some((401, "user_invalid_credentials")),
                Change::Deleted => Some((404, "user_not_found")),
                Change::Nothing | Change::Rehashed => None,
            };
            match expected {
                Some(expected) => assert_eq!(refused(&answer), expected, "{case}"),
                None => assert_eq!(answer.status, accepted, "{case}: {}", answer.body),
            }
            match change {
                Change::Blocked => assert_eq!(stored.boolean("status"), Some(false), "{case}"),
                Change::Reset => assert_eq!(stored.string("password").as_deref(), Some(RESET), "{case}"),
                Change::Deleted => assert!(stored.is_empty(), "{case}"),
                Change::Nothing | Change::Rehashed => {}
            }
            if expected.is_some() {
                assert_ne!(stored.string("email").as_deref(), Some("new@example.com"), "{case}");
                assert_ne!(stored.string("phone").as_deref(), Some("+15550000002"), "{case}");
            }
        }
        remove_databases("locked-user");
    }
}
