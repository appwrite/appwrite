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

#[cfg(test)]
mod tests {
    fn upstream() {
        // ok: rust.appwrite.client-follows-redirects
        let client = Client::new().with_follow_redirects(true);
    }
}
