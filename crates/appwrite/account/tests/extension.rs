//! An edition's `account` model ([`Hooks::account_model`]): what it renders follows CE's
//! attributes, on a read, a write and a sign-up, and CE's model renders nothing more.

mod support;

use std::sync::Arc;

use appwrite_core::database::documents::User;
use appwrite_core::platform::{BoxFuture, Context, DefaultHooks, Hooks};
use appwrite_core::response::Extension;
use serde_json::{Value as Json, json};
use support::{ADA, Commands, fake_redis, platform_with, pools, remove_databases, seed, send_json};
use utopia_cache::Memory;

/// Renders the account's owner and project after CE's, as Cloud's console account renders the
/// user's payment methods.
struct Owned;

impl Hooks for Owned {
    fn account_model<'a>(
        &'a self,
        context: &'a Context,
        user: &'a User,
    ) -> BoxFuture<'a, appwrite_core::Result<Extension>> {
        Box::pin(async move {
            Ok(vec![("owner", json!(user.id)), ("ownerProject", json!(context.project.id)), ("nothing", Json::Null)])
        })
    }
}

fn keys(body: &Json) -> Vec<&str> {
    body.as_object().unwrap().keys().map(String::as_str).collect()
}

#[utopia_async::test]
async fn an_edition_s_account_attributes_follow_ce_s() {
    let pools = pools("account-extension").await;
    seed(&pools, "{}").await;
    let serve = |hooks: Arc<dyn Hooks>| {
        let pools = pools.clone();
        async move {
            platform_with(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None, "self-hosted", hooks)
                .await
                .module(&appwrite_account::Account)
        }
    };

    let edition = serve(Arc::new(Owned)).await;
    let read = send_json(&edition, "GET", "/v1/account", &[ADA], None).await;
    assert_eq!(read.status, 200, "{}", read.body);
    let order = keys(&read.body);
    assert_eq!(order[order.len() - 5..], ["impersonator", "impersonatorUserId", "owner", "ownerProject", "nothing"]);
    assert_eq!((&read.body["owner"], &read.body["ownerProject"]), (&json!("u1"), &json!("p1")));
    assert_eq!(read.body["nothing"], Json::Null);

    let written = send_json(&edition, "PATCH", "/v1/account/name", &[ADA], Some(&json!({"name": "Ada L."}))).await;
    assert_eq!(written.status, 200, "{}", written.body);
    assert_eq!(keys(&written.body), order);
    assert_eq!(written.body["owner"], json!("u1"));

    let account = json!({"userId": "neo", "email": "neo@example.com", "password": "correct-horse-battery"});
    let signed_up = send_json(&edition, "POST", "/v1/account", &[], Some(&account)).await;
    assert_eq!(signed_up.status, 201, "{}", signed_up.body);
    assert_eq!(keys(&signed_up.body), order);
    assert_eq!(signed_up.body["owner"], json!("neo"));

    let ce = serve(Arc::new(DefaultHooks)).await;
    let read = send_json(&ce, "GET", "/v1/account", &[ADA], None).await;
    assert_eq!(read.status, 200, "{}", read.body);
    assert_eq!(keys(&read.body).last(), Some(&"impersonatorUserId"));
    remove_databases("account-extension");
}
