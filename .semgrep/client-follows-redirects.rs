fn clients() {
    // ruleid: rust.appwrite.client-follows-redirects
    let client = Client::new().with_follow_redirects(true);
    // ruleid: rust.appwrite.client-follows-redirects
    let client = Client::new().with_max_redirects(5);
    // ok: rust.appwrite.client-follows-redirects
    let client = Client::new().with_follow_redirects(false);
    // ok: rust.appwrite.client-follows-redirects
    let client = Client::new().with_max_redirects(0);
    // ok: rust.appwrite.client-follows-redirects
    let client = Client::new().with_destinations(Arc::new(PublicInternet::new()));
}

fn restricted(installed: Option<&Client>) -> Remote {
    let client = installed.cloned().unwrap_or_else(|| {
        Client::new().with_destinations(Arc::new(PublicInternet::new())).with_trace_propagation(false)
    });
    Remote {
        // ok: rust.appwrite.client-follows-redirects
        photos: client.with_max_redirects(5).with_timeout(Duration::from_secs(5)),
        // ruleid: rust.appwrite.client-follows-redirects
        browser: installed.cloned().unwrap_or_default().with_max_redirects(5),
    }
}

fn unrestricted(installed: Option<&Client>) {
    let client = installed.cloned().unwrap_or_default();
    // ruleid: rust.appwrite.client-follows-redirects
    let browser = client.with_max_redirects(5);
    // ok: rust.appwrite.client-follows-redirects
    let photos = Client::new().with_destinations(Arc::new(PublicInternet::new())).with_max_redirects(5);
    // ruleid: rust.appwrite.client-follows-redirects
    let open = Client::new().with_destinations(Arc::new(Anywhere)).with_max_redirects(5);
    let wide = installed.cloned().unwrap_or_else(|| Client::new().with_destinations(Arc::new(Anywhere)));
    // ruleid: rust.appwrite.client-follows-redirects
    let wider = wide.with_max_redirects(5);
}

#[cfg(test)]
mod tests {
    fn upstream() {
        // ok: rust.appwrite.client-follows-redirects
        let client = Client::new().with_follow_redirects(true);
    }
}
