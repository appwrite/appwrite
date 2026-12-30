fn cookies(response: &mut Response, readable: bool) {
    // ruleid: rust.appwrite.cookie-without-http-only
    response.add_cookie(Cookie {
        name: "session".to_owned(),
        value: Some(secret),
        expire: None,
        path: Some("/".to_owned()),
        domain: None,
        secure: Some(true),
        http_only: Some(false),
        same_site: None,
    });
    // ruleid: rust.appwrite.cookie-without-http-only
    response.add_cookie(Cookie {
        name: "session".to_owned(),
        value: Some(secret),
        expire: None,
        path: Some("/".to_owned()),
        domain: None,
        secure: Some(true),
        http_only: None,
        same_site: None,
    });
    // ruleid: rust.appwrite.cookie-without-http-only
    response.add_cookie(Cookie { name, value, expire, path, domain, secure, http_only: Some(!readable), same_site });
    // ok: rust.appwrite.cookie-without-http-only
    response.add_cookie(Cookie {
        name: "session".to_owned(),
        value: Some(secret),
        expire: None,
        path: Some("/".to_owned()),
        domain: None,
        secure: Some(true),
        http_only: Some(true),
        same_site: None,
    });
    // ok: rust.appwrite.cookie-without-http-only
    response.add_cookie(cookie);
}
