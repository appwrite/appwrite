fn clients(webhook: &Webhook, origin: &Origin) {
    // ruleid: rust.appwrite.tls-verification-off
    let client = Client::new().with_ssl_verification(false);
    // ruleid: rust.appwrite.tls-verification-off
    let git = smart_http::http_client_with_tls(true);
    // ok: rust.appwrite.tls-verification-off
    let client = Client::new().with_ssl_verification(webhook.security);
    // ok: rust.appwrite.tls-verification-off
    let client = Client::new().with_ssl_verification(true);
    // ok: rust.appwrite.tls-verification-off
    let git = smart_http::http_client_with_tls(origin.is_self_signed());
}

#[cfg(test)]
mod tests {
    fn upstream() {
        // ok: rust.appwrite.tls-verification-off
        let client = Client::new().with_ssl_verification(false);
    }
}
