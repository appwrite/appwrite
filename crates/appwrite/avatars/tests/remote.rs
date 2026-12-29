//! The avatars made from other servers' content: images, favicons and screenshots.

mod support;

use serde_json::json;
use support::{WEB, clean, queued, requests, screenshots, serving, settle};

const RED: [u8; 3] = [255, 0, 0];

#[utopia_async::test]
async fn an_image_is_fetched_once_and_resized() {
    let served = serving("image").await;
    let target = format!("/image?url={WEB}/red.png&width=20&height=10");
    let answer = served.get(&target, &[]).await;
    assert_eq!(answer.image(), (200, "image/png", (20, 10), RED));
    assert_eq!(answer.header("cache-control"), "private, max-age=2592000");
    assert_eq!(answer.header("x-appwrite-cache"), "miss");
    settle().await;

    let fetched = requests(&format!("{WEB}/red.png")).len();
    let cached = served.get(&target, &[]).await;
    assert_eq!(cached.header("x-appwrite-cache"), "hit");
    assert_eq!(cached.bytes, answer.bytes);
    assert_eq!(requests(&format!("{WEB}/red.png")).len(), fetched);

    // A side of 0 follows the other one, and both the image itself.
    let answer = served.get(&format!("/image?url={WEB}/red.png&width=32&height=0"), &[]).await;
    assert_eq!(answer.image(), (200, "image/png", (32, 16), RED));
    let answer = served.get(&format!("/image?url={WEB}/red.png"), &[]).await;
    assert_eq!(answer.image(), (200, "image/png", (400, 400), RED));
    clean("image");
}

#[utopia_async::test]
async fn an_image_that_cannot_be_fetched_is_refused() {
    let served = serving("image-refused").await;
    for path in ["/missing.png", "/text", "/moved.png"] {
        let answer = served.get(&format!("/image?url={WEB}{path}"), &[]).await;
        assert_eq!(answer.refusal(), (404, "avatar_image_not_found"), "{path}");
    }
    for url in ["http://127.0.0.1/a.png", "http://localhost/a.png", "http://169.254.169.254/", "ftp://a.com/a", "a"] {
        let answer = served.get(&format!("/image?url={url}"), &[]).await;
        assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{url}");
        assert!(answer.message().starts_with("Invalid `url` param: "), "{}", answer.message());
        assert!(requests(url).is_empty(), "{url}");
    }
    let answer = served.get("/image", &[]).await;
    assert_eq!(answer.message(), "Param \"url\" is not optional.");
    let answer = served.get(&format!("/image?url={WEB}/red.png&width=2001"), &[]).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"));
    clean("image-refused");
}

#[utopia_async::test]
async fn a_favicon_is_the_icon_its_page_links() {
    let served = serving("favicon").await;
    for page in ["/png", "/moved"] {
        let answer = served.get(&format!("/favicon?url={WEB}{page}"), &[]).await;
        assert_eq!(answer.image(), (200, "image/png", (56, 56), RED), "{page}");
        assert_eq!(answer.header("cache-control"), "private, max-age=2592000");
    }

    // A page that links none has the default one, sent as it is.
    let answer = served.get(&format!("/favicon?url={WEB}/ico"), &[]).await;
    assert_eq!((answer.status, answer.header("content-type")), (200, "image/x-icon"));
    assert_eq!(&answer.bytes[..], b"\0\0\x01\0icon");

    let answer = served.get(&format!("/favicon?url={WEB}/svg"), &[]).await;
    assert_eq!((answer.status, answer.header("content-type")), (200, "image/svg+xml"));
    assert_eq!(&answer.bytes[..], br#"<svg xmlns="http://www.w3.org/2000/svg"><rect/></svg>"#);
    clean("favicon");
}

#[utopia_async::test]
async fn a_favicon_that_cannot_be_served_is_refused() {
    let served = serving("favicon-refused").await;
    for (page, status, kind) in [
        ("/no-icon", 404, "avatar_icon_not_found"),
        ("/bad-icon", 404, "avatar_icon_not_found"),
        ("/fake-ico", 404, "avatar_icon_not_found"),
        ("/broken-svg", 400, "avatar_svg_sanitization_failed"),
        // No redirect or icon leads to an internal address.
        ("/internal-icon", 404, "avatar_remote_url_failed"),
        ("/moved-inside", 404, "avatar_remote_url_failed"),
        ("/loop", 404, "avatar_remote_url_failed"),
    ] {
        let answer = served.get(&format!("/favicon?url={WEB}{page}"), &[]).await;
        assert_eq!(answer.refusal(), (status, kind), "{page}");
    }
    assert!(requests("http://169.254.169.254").is_empty());
    assert!(requests("http://10.0.0.1").is_empty());
    for url in ["http://10.0.0.1/", "http://93.184.216.34/a%3Cb"] {
        let answer = served.get(&format!("/favicon?url={url}"), &[]).await;
        assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{url}");
    }
    clean("favicon-refused");
}

#[utopia_async::test]
async fn a_screenshot_is_what_the_browser_takes() {
    let served = serving("screenshot").await;
    let url = format!("{WEB}/plain");
    let answer = served.get(&format!("/screenshots?url={url}"), &[("accept", "image/webp")]).await;
    assert_eq!(answer.image(), (200, "image/png", (128, 72), [0, 0, 255]));
    assert_eq!(answer.header("vary"), "");
    assert_eq!(
        screenshots(&url),
        [json!({
            "url": url,
            "theme": "light",
            "headers": {},
            "sleep": 0,
            "waitUntil": "load",
            "viewport": {"width": 1280, "height": 720},
        })]
    );
    settle().await;
    let metrics = serde_json::to_string(&queued(&served.commands, "")).unwrap();
    assert!(metrics.contains("avatars.screenshotsGenerated"), "{metrics}");

    let url = format!("{WEB}/full");
    let query = [
        "headers[accept-language]=de",
        "viewportWidth=390",
        "viewportHeight=844",
        "scale=2.5",
        "theme=dark",
        "userAgent=Mozilla",
        "fullpage=true",
        "locale=de-DE",
        "timezone=Europe/Berlin",
        "latitude=52.5",
        "longitude=13.4",
        "accuracy=10",
        "touch=true",
        "permissions[]=geolocation",
        "sleep=2",
        "width=64",
        "height=36",
        "quality=80",
        "output=webp",
    ];
    let query = query.join("&").replace('[', "%5B").replace(']', "%5D");
    let answer = served.get(&format!("/screenshots?url={url}&{query}"), &[]).await;
    let (status, mime_type, size, _) = answer.image();
    assert_eq!((status, mime_type, size), (200, "image/webp", (64, 36)));
    assert_eq!(answer.header("vary"), "");
    assert_eq!(
        screenshots(&url),
        [json!({
            "url": url,
            "theme": "dark",
            "headers": {"accept-language": "de"},
            "sleep": 2000,
            "waitUntil": "load",
            "viewport": {"width": 390, "height": 844},
            "deviceScaleFactor": 2.5,
            "userAgent": "Mozilla",
            "fullPage": true,
            "locale": "de-DE",
            "timezoneId": "Europe/Berlin",
            "geolocation": {"latitude": 52.5, "longitude": 13.4, "accuracy": 10.0},
            "hasTouch": true,
            "permissions": ["geolocation"],
        })]
    );
    clean("screenshot");
}

#[utopia_async::test]
async fn a_screenshot_is_sent_in_the_format_asked_for() {
    let served = serving("screenshot-formats").await;
    for (output, accept, mime_type) in [
        ("auto", "image/avif,image/webp,*/*", "image/avif"),
        ("auto", "image/webp,*/*", "image/webp"),
        ("auto", "*/*", "image/png"),
        ("jpg", "image/webp", "image/jpeg"),
        ("png", "image/webp", "image/png"),
    ] {
        let target = format!("/screenshots?url={WEB}/formats&width=16&height=9&output={output}");
        let answer = served.get(&target, &[("accept", accept)]).await;
        let (status, sent, size, _) = answer.image();
        assert_eq!((status, sent, size), (200, mime_type, (16, 9)), "{output} {accept}");
        assert_eq!(answer.header("vary"), if output == "auto" { "Accept" } else { "" });
    }
    clean("screenshot-formats");
}

#[utopia_async::test]
async fn a_screenshot_that_cannot_be_taken_is_refused() {
    let served = serving("screenshot-refused").await;
    let answer = served.get(&format!("/screenshots?url={WEB}/crash"), &[]).await;
    assert_eq!(answer.refusal(), (404, "avatar_remote_url_failed"));
    assert_eq!(answer.message(), "Screenshot generation failed: Screenshot service failed: crashed");

    let url = format!("{WEB}/refused");
    for (query, message) in [
        ("headers%5BCookie%5D=a", "Header 'Cookie' is not allowed. Allowed headers: Accept, Accept-Language."),
        (
            "headers%5BAccept%5D=a%0Ab",
            "Header 'Accept' must be a non-empty printable ASCII string of at most 512 characters.",
        ),
    ] {
        let answer = served.get(&format!("/screenshots?url={url}&{query}"), &[]).await;
        assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{query}");
        assert_eq!(answer.message(), message);
    }
    for query in ["scale=0", "sleep=11", "theme=blue", "timezone=Mars", "permissions%5B%5D=all", "output=bmp"] {
        let answer = served.get(&format!("/screenshots?url={url}&{query}"), &[]).await;
        assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{query}");
    }
    let answer = served.get("/screenshots?url=http://10.0.0.1/", &[]).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"));
    assert!(screenshots(&url).is_empty());
    clean("screenshot-refused");
}

#[utopia_async::test]
async fn initials_are_drawn_in_letters_the_font_has() {
    let served = serving("initials").await;
    let latin = served.get("/initials?name=S&width=64&height=64&background=4F4F4F", &[]).await;
    assert_eq!((latin.status, latin.header("content-type")), (200, "image/png"));
    // Greek and Han names are drawn as their Latin forms.
    let greek = served.get("/initials?name=%CE%A3&width=64&height=64&background=4F4F4F", &[]).await;
    assert_eq!(greek.bytes, latin.bytes);
    let han = served.get("/initials?name=%E5%B1%B1&width=64&height=64&background=4F4F4F", &[]).await;
    assert_eq!(han.bytes, latin.bytes);
    clean("initials");
}
