//! An edition's `account` model ([`Hooks::account_model`]): what it renders follows CE's
//! attributes, on a read, a write and a sign-up, and CE's model renders nothing more.

mod support;

use std::sync::Arc;

use appwrite_core::database::documents::User;
use appwrite_core::platform::{BoxFuture, Context, DefaultHooks, Hooks};
use appwrite_core::response::Extension;
use serde_json::{Value as Json, json};
use support::{
    ADA, Arguments, Commands, fake_redis, messages, platform_configured, platform_with, pools, recording_redis,
    remove_databases, seed, send_json,
};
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

/// Sends the mail of a request that names the brand for that brand.
struct Brands;

impl Hooks for Brands {
    fn mail_platform(&self, context: &Context) -> Option<Json> {
        (context.request.header_or_empty("x-appwrite-platform") == "Brand").then(|| {
            let mut platform = context.state.config.platform.clone();
            platform["platformName"] = "Brand".into();
            platform["emailSenderName"] = "Brand Mail".into();
            platform["logoUrl"] = "https://brand.example/logo.png".into();
            platform
        })
    }
}

#[utopia_async::test]
async fn an_edition_picks_the_platform_a_mail_is_sent_for() {
    let pools = pools("account-brand").await;
    seed(&pools, r#"{"sessionAlerts": true}"#).await;
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let served =
        platform_configured(&pools, Arc::new(Memory::new()), redis, None, "cloud", Arc::new(Brands), |config| {
            config.smtp_host = "maildev".to_owned();
        })
        .await
        .module(&appwrite_account::Account);

    let body = json!({"email": "root@example.com", "url": "http://localhost/reset"});
    let console = ("x-appwrite-project", "console");
    for headers in [vec![console, ("x-appwrite-platform", "Brand")], vec![console]] {
        let answer = send_json(&served, "POST", "/v1/account/recovery", &headers, Some(&body)).await;
        assert_eq!(answer.status, 201, "{}", answer.body);
        support::settle().await;
    }
    let mails = messages(&sent, "LPUSH", "utopia-queue.queue.v1-mails");
    let mails: Vec<&Json> = mails.iter().map(|job| &job["payload"]).collect();
    assert_eq!(mails.len(), 2, "{mails:?}");
    for (mail, name, sender) in [(mails[0], "Brand", "Brand Mail"), (mails[1], "Appwrite", "Appwrite")] {
        assert_eq!(mail["variables"]["project"], name);
        assert_eq!(mail["customMailOptions"], json!({"senderName": sender}));
        assert_eq!(mail["platform"]["platformName"], name);
    }
    assert_eq!(mails[0]["platform"]["logoUrl"], "https://brand.example/logo.png");

    // The alert of a sign-in is built apart from the other mails; the first session sends none.
    let account = json!({"userId": "neo", "email": "neo@example.com", "password": "correct horse battery"});
    let signed_up = send_json(&served, "POST", "/v1/account", &[], Some(&account)).await;
    assert_eq!(signed_up.status, 201, "{}", signed_up.body);
    let password = json!({"email": "neo@example.com", "password": "correct horse battery"});
    for headers in [vec![], vec![("x-appwrite-platform", "Brand")]] {
        let answer = send_json(&served, "POST", "/v1/account/sessions/email", &headers, Some(&password)).await;
        assert_eq!(answer.status, 201, "{}", answer.body);
        support::settle().await;
    }
    let mails = messages(&sent, "LPUSH", "utopia-queue.queue.v1-mails");
    assert_eq!(mails.len(), 3, "{mails:?}");
    let alert = &mails[2]["payload"];
    assert_eq!((&alert["template"], &alert["platform"]["platformName"]), (&json!("session-alert"), &json!("Brand")));
    remove_databases("account-brand");
}
