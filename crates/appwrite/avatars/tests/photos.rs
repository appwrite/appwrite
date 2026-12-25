//! The photos of users and teams: where they come from, and who may change them.

mod support;

use serde_json::json;
use support::{
    ADA, BOB, EVE, GRAVATAR, LIBRAVATAR, LIBRAVATAR_PROXY, WEB, clean, gravatar, key, libravatar, photos, picture,
    queued, requests, serving,
};
use support::{serving_with, settle};
use utopia_database::Value;
use utopia_image::OutputFormat;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

fn blue(format: OutputFormat) -> Vec<u8> {
    picture(300, 200, "#0000FF", format)
}

#[utopia_async::test]
async fn a_user_photo_falls_back_from_one_source_to_the_next() {
    let served = serving("sources").await;
    let read = key(&["avatars.read"]);
    let key = [("x-appwrite-key", read.as_str())];

    // Bob's email address has a photo at Gravatar, whatever its case and spacing.
    let answer = served.get("/photo?userId=bob", &key).await;
    assert_eq!(answer.image(), (200, "image/png", (256, 256), GREEN));
    assert_eq!(answer.header("cache-control"), "private, no-store");
    assert_eq!(requests(&gravatar(GRAVATAR)).len(), 1);
    let own = served.get("/photo", &[BOB]).await;
    assert_eq!(own.bytes, answer.bytes);
    let hashed = served.get(&format!("/photo?emailHash={GRAVATAR}"), &[ADA]).await;
    assert_eq!(hashed.bytes, answer.bytes);

    // An identity's photo comes first.
    for (id, photo) in [("i1", format!("{WEB}/oauth.png")), ("i2", format!("{WEB}/missing.png"))] {
        let fields = [("userId", Value::from("bob")), ("photo", Value::from(photo.as_str()))];
        served.db.create_document("identities", support::document(id, &[], &fields)).await.unwrap();
    }
    let answer = served.get("/photo?userId=bob&width=64&height=64&output=jpg", &key).await;
    let (status, mime_type, size, [red, green, blue]) = answer.image();
    assert_eq!((status, mime_type, size), (200, "image/jpeg", (64, 64)));
    assert!(red > 240 && green < 15 && blue < 15);

    // Ada has none, so her initials are drawn, and Eve has no name either.
    let ada = served.get("/photo", &[ADA]).await;
    let initials = served.get("/initials?name=Ada+Byron&width=256&height=256&background=4F4F4F", &[]).await;
    assert_eq!(ada.image().2, (256, 256));
    assert_eq!(ada.bytes, initials.bytes);
    let named = served.get("/photo?name=Ada+Byron", &[]).await;
    assert_eq!(named.bytes, ada.bytes);
    let renamed = served.get("/photo?name=Zed&userId=ada", &key).await;
    assert_ne!(renamed.bytes, ada.bytes);
    let eve = served.get("/photo?userId=eve", &key).await;
    let guest = served.get("/photo", &[]).await;
    assert_eq!(eve.status, 200);
    assert_eq!(guest.bytes, eve.bytes);

    let answer = served.get("/photo?userId=nobody", &key).await;
    assert_eq!(answer.refusal(), (404, "user_not_found"));
    clean("sources");
}

#[utopia_async::test]
async fn libravatar_is_asked_once_for_a_photo_gravatar_does_not_have() {
    let served = serving("libravatar").await;
    let answer = served.get(&format!("/photo?emailHash={LIBRAVATAR}"), &[]).await;
    assert_eq!(answer.image(), (200, "image/png", (256, 256), BLUE));

    // Neither has this one, and Libravatar does not send the request on to Gravatar's again.
    let nowhere = "2".repeat(64);
    let answer = served.get(&format!("/photo?emailHash={nowhere}&name=Ada+Byron"), &[]).await;
    assert_eq!(answer.bytes, served.get("/photo?name=Ada+Byron", &[]).await.bytes);
    assert_eq!(requests(&gravatar(&nowhere)).len(), 1);
    assert_eq!(requests(&libravatar(&nowhere)).len(), 1);
    assert_eq!(requests(LIBRAVATAR_PROXY).len(), 0);
    clean("libravatar");
}

#[utopia_async::test]
async fn a_user_replaces_and_deletes_their_photo() {
    let served = serving("replace").await;
    let answer = served.put("/photo", &[ADA], &[], Some(("a.png", &blue(OutputFormat::Png)))).await;
    assert_eq!((answer.status, &answer.body["$id"]), (200, &json!("ada")), "{}", answer.body);
    assert!(answer.body.get("photoId").is_none(), "{}", answer.body);
    let first = photos("_photos/ada/");
    assert_eq!(first.len(), 1);
    let answer = served.get("/photo?width=0&height=0", &[ADA]).await;
    assert_eq!(answer.image(), (200, "image/png", (300, 200), BLUE));
    let ada = served.db.get_document("users", "ada", Vec::new(), false).await.unwrap();
    assert_eq!(ada.get("photoSize"), Some(&Value::from(blue(OutputFormat::Png).len() as i64)));
    settle().await;
    let audits = queued(&served.commands, "audits");
    let audit = audits.iter().find(|audit| audit["event"] == "user.update").expect("the change is audited");
    assert_eq!(audit["resource"], "user/ada");
    let events =
        served.commands.lock().unwrap().iter().any(|command| {
            command[0].eq_ignore_ascii_case("PUBLISH") && command[2].contains("users.ada.update.avatar")
        });
    assert!(events, "the change is published");

    // The next one takes its place, on disk too.
    let answer = served.put("/photo", &[ADA], &[], Some(("a.WEBP", &blue(OutputFormat::Webp)))).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let second = photos("_photos/ada/");
    assert_eq!(second.len(), 1);
    assert_ne!(first, second);

    // A deleted photo is a placeholder, not the next source.
    let answer = served.send("DELETE", "/v1/avatars/photo", &[ADA], Vec::new()).await;
    assert_eq!((answer.status, answer.bytes.len()), (204, 0));
    assert_eq!(photos("_photos/ada/").len(), 1);
    let answer = served.get("/photo", &[ADA]).await;
    let (status, _, _, centre) = answer.image();
    assert_eq!(status, 200);
    assert_ne!(centre, BLUE);
    assert_ne!(answer.bytes, served.get("/photo?name=Ada+Byron", &[]).await.bytes);
    settle().await;
    let audits = queued(&served.commands, "audits");
    assert_eq!(audits.iter().filter(|audit| audit["resource"] == "user/ada").count(), 3);
    clean("replace");
}

#[utopia_async::test]
async fn only_a_key_with_users_write_changes_another_users_photo() {
    let served = serving("others").await;
    let png = blue(OutputFormat::Png);
    let file = Some(("a.png", png.as_slice()));
    let other = [("userId", "dan")];

    let answer = served.put("/photo", &[EVE], &other, file).await;
    assert_eq!(answer.refusal(), (401, "general_unauthorized_scope"));
    assert_eq!(answer.message(), "Missing users.write scope to change another user's photo");
    let answer = served.put("/photo", &[EVE], &[("userId", "eve")], file).await;
    assert_eq!(answer.status, 200, "{}", answer.body);

    let avatars = key(&["avatars.write"]);
    let answer = served.put("/photo", &[("x-appwrite-key", &avatars)], &other, file).await;
    assert_eq!(answer.refusal(), (401, "general_unauthorized_scope"));
    let users = key(&["users.write"]);
    let users = [("x-appwrite-key", users.as_str())];
    let answer = served.put("/photo", &users, &other, file).await;
    assert_eq!((answer.status, &answer.body["$id"]), (200, &json!("dan")), "{}", answer.body);
    let answer = served.put("/photo", &users, &[("userId", "nobody")], file).await;
    assert_eq!(answer.refusal(), (404, "user_not_found"));
    // A key is no user, so it has to name one.
    let answer = served.put("/photo", &users, &[], file).await;
    assert_eq!(answer.refusal(), (401, "user_unauthorized"));
    let answer = served
        .send(
            "DELETE",
            "/v1/avatars/photo",
            &[users[0], ("content-type", "application/json")],
            br#"{"userId":"dan"}"#.to_vec(),
        )
        .await;
    assert_eq!(answer.status, 204);
    let answer = served.put("/photo", &[], &[], file).await;
    assert_eq!(answer.refusal(), (401, "general_unauthorized_scope"));
    clean("others");
}

#[utopia_async::test]
async fn an_upload_that_is_no_photo_is_refused() {
    let served = serving("uploads").await;
    let png = blue(OutputFormat::Png);
    let gif = picture(4, 4, "#0000FF", OutputFormat::Gif);
    let mut large = png.clone();
    large.resize(5 * 1024 * 1024 + 1, 0);
    for (name, file, status, kind) in [
        ("a.gif", &png, 400, "storage_file_type_unsupported"),
        ("a.png", &gif, 400, "storage_file_type_unsupported"),
        ("a.png", &b"text".to_vec(), 400, "storage_file_type_unsupported"),
        ("a.png", &large, 400, "storage_invalid_file_size"),
    ] {
        let answer = served.put("/photo", &[ADA], &[], Some((name, file))).await;
        assert_eq!(answer.refusal(), (status, kind), "{name}: {}", answer.body);
    }
    let answer = served.put("/photo", &[ADA], &[("note", "a")], None).await;
    assert_eq!(answer.refusal(), (400, "storage_file_empty"), "{}", answer.body);
    let range = ("content-range", "bytes 0-9/100");
    let answer = served.put("/photo", &[ADA, range], &[], Some(("a.png", &png))).await;
    assert_eq!(answer.refusal(), (400, "storage_invalid_content_range"), "{}", answer.body);
    let ada = served.db.get_document("users", "ada", Vec::new(), false).await.unwrap();
    assert!(ada.get("photoId").is_none_or(|photo| utopia_database::value::to_text(photo).is_empty()));
    clean("uploads");
}

#[utopia_async::test]
async fn a_team_photo_is_changed_by_who_may_update_the_team() {
    let served = serving("teams").await;
    let png = blue(OutputFormat::Png);
    let file = Some(("a.png", png.as_slice()));

    // Without a photo, the team's initials.
    let answer = served.get("/teams/crew/photo", &[BOB]).await;
    let initials = served.get("/photo?name=Crew", &[]).await;
    assert_eq!((answer.status, &answer.bytes), (200, &initials.bytes));
    assert_eq!(answer.header("cache-control"), "private, no-store");

    let answer = served.put("/teams/crew/photo", &[BOB], &[], file).await;
    assert_ne!(answer.status, 200, "a member is no owner");
    assert_eq!(photos("_photos_teams/crew/").len(), 0);
    let answer = served.put("/teams/crew/photo", &[ADA], &[], file).await;
    assert_eq!((answer.status, &answer.body["name"]), (200, &json!("Crew")), "{}", answer.body);
    let answer = served.get("/teams/crew/photo?width=30&height=20&output=webp", &[BOB]).await;
    let (status, mime_type, size, centre) = answer.image();
    assert_eq!((status, mime_type, size), (200, "image/webp", (30, 20)));
    assert!(centre[2] > 240 && centre != RED);

    let answer = served.send("DELETE", "/v1/avatars/teams/crew/photo", &[ADA], Vec::new()).await;
    assert_eq!(answer.status, 204);
    assert_eq!(photos("_photos_teams/crew/").len(), 1);
    settle().await;
    let audits = queued(&served.commands, "audits");
    let audited = audits.iter().filter(|audit| audit["event"] == "team.update" && audit["resource"] == "team/crew");
    assert_eq!(audited.count(), 2);

    // To someone outside it there is no team.
    let write = key(&["teams.write"]);
    let answer = served.put("/teams/none/photo", &[("x-appwrite-key", &write)], &[], file).await;
    assert_eq!(answer.refusal(), (404, "team_not_found"));
    let answer = served.get("/teams/crew/photo", &[]).await;
    assert_eq!(answer.refusal(), (401, "general_unauthorized_scope"));
    clean("teams");
}

#[utopia_async::test]
async fn the_teams_switch_covers_team_photos() {
    let served = serving_with("switch", r#"{"teams":false}"#).await;
    let answer = served.get("/teams/crew/photo", &[ADA]).await;
    assert_eq!(answer.refusal(), (403, "general_service_disabled"));
    assert_eq!(served.get("/photo", &[ADA]).await.status, 200);
    clean("switch");
}

/// An upload removes the file of the photo it replaced, never the one another upload just stored.
#[utopia_async::test]
async fn racing_uploads_keep_the_photo_in_use() {
    let served = serving("race").await;
    let png = blue(OutputFormat::Png);
    let file = Some(("a.png", png.as_slice()));
    let (first, second, third) = futures_util::join!(
        served.put("/photo", &[BOB], &[], file),
        served.put("/photo", &[BOB], &[], file),
        served.put("/photo", &[BOB], &[], file),
    );
    for answer in [first, second, third] {
        assert_eq!(answer.status, 200, "{}", answer.body);
    }
    let bob = served.db.get_document("users", "bob", Vec::new(), false).await.unwrap();
    let files = photos("_photos/bob/");
    let photo_id = utopia_database::value::to_text(bob.get("photoId").unwrap());
    assert!(files.iter().any(|path| path.ends_with(&photo_id)), "{photo_id}: {files:?}");
    clean("race");
}

/// Initials and the placeholder come in the format and size asked for, as a photo does.
#[utopia_async::test]
async fn a_drawn_photo_is_sent_as_asked_for() {
    /// `render::SURFACE`, which both are drawn on.
    const SURFACE: [u8; 3] = [0x4F; 3];
    let served = serving("drawn").await;
    // `eve` has no name, so no initials either.
    for (target, caller) in
        [("/photo?name=Ada+Byron", ADA), ("/photo?userId=current()", EVE), ("/teams/crew/photo?", ADA)]
    {
        for (output, mime_type) in [("jpg", "image/jpeg"), ("webp", "image/webp")] {
            let answer = served.get(&format!("{target}&width=60&height=40&output={output}"), &[caller]).await;
            let (status, sent, size, _) = answer.image();
            assert_eq!((status, sent, size), (200, mime_type, (60, 40)), "{target}");
            assert_eq!(utopia_storage::mime::detect(&answer.bytes), mime_type, "{target}");
            let corner = image::load_from_memory(&answer.bytes).unwrap().to_rgb8().get_pixel(0, 0).0;
            assert!(corner.iter().zip(SURFACE).all(|(a, b)| a.abs_diff(b) <= 3), "{target}: {corner:?}");
        }
    }
    clean("drawn");
}

/// An uploaded photo is rendered once per size, until it changes.
#[utopia_async::test]
async fn an_uploaded_photo_is_rendered_once() {
    let served = serving("cached").await;
    let png = blue(OutputFormat::Png);
    let write = key(&["avatars.write", "users.write", "avatars.read", "users.read"]);
    let write = ("x-appwrite-key", write.as_str());
    let answer = served.put("/photo", &[write], &[("userId", "dan")], Some(("a.png", &png))).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let small = "/photo?userId=dan&width=40&height=40";
    let first = served.get(small, &[write]).await;
    assert_eq!(first.image(), (200, "image/png", (40, 40), BLUE));
    settle().await;

    // The upload is gone, so only the cache has the photo, and only as it was asked for.
    std::fs::remove_file(&photos("_photos/dan/")[0]).unwrap();
    let again = served.get(small, &[write]).await;
    assert_eq!((again.status, &again.bytes), (200, &first.bytes));
    assert_eq!(again.header("content-type"), "image/png");
    assert_eq!(again.header("cache-control"), "private, no-store");
    let other = served.get("/photo?userId=dan&width=41&height=40", &[write]).await;
    assert_ne!(other.image().3, BLUE);

    // What the deletes worker removes the entries by, when the photo or the user goes.
    let entries = served.db.find("cache", Vec::new(), utopia_database::PermissionType::Read).await.unwrap();
    let text = |name: &str| utopia_database::value::to_text(entries[0].get(name).unwrap());
    assert_eq!((entries.len(), text("resource"), text("resourceType")), (1, "user/dan".into(), "photos".into()));

    let red = picture(300, 200, "#FF0000", OutputFormat::Png);
    let answer = served.put("/photo", &[write], &[("userId", "dan")], Some(("a.png", &red))).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(served.get(small, &[write]).await.image().3, RED);
    settle().await;
    let deletes = queued(&served.commands, "deletes");
    let purges: Vec<_> = deletes.iter().filter(|message| message["type"] == "cacheByResource").collect();
    assert_eq!(purges.len(), 1, "the first upload replaced nothing");
    assert_eq!((&purges[0]["resource"], &purges[0]["resourceType"]), (&json!("user/dan"), &json!("photos")));
    clean("cached");
}

/// A photo that cannot be decoded is sent as it is, and never cached as another type.
#[utopia_async::test]
async fn a_photo_that_cannot_be_decoded_is_not_cached() {
    let served = serving("undecodable").await;
    let mut png = blue(OutputFormat::Png);
    png.truncate(40);
    let answer = served.put("/photo", &[EVE], &[], Some(("a.png", &png))).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let answer = served.get("/photo", &[EVE]).await;
    assert_eq!((answer.status, answer.bytes.as_ref()), (200, png.as_slice()));
    settle().await;
    let entries = served.db.find("cache", Vec::new(), utopia_database::PermissionType::Read).await.unwrap();
    assert!(entries.is_empty());
    clean("undecodable");
}
