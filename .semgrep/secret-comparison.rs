fn find(keys: &[Key], header: &str, signature: &str, expected: &str) {
    // ruleid: rust.appwrite.secret-comparison
    let stored = keys.iter().find(|k| k.secret == header);
    // ruleid: rust.appwrite.secret-comparison
    if signature != expected {
        return;
    }
    // ruleid: rust.appwrite.secret-comparison
    if header == &session.secret {
        return;
    }
    // ok: rust.appwrite.secret-comparison
    let stored = keys.iter().find(|k| utopia_auth::hash_equals(k.secret.as_bytes(), header.as_bytes()));
    // ok: rust.appwrite.secret-comparison
    if client_secret != "123456" {
        return;
    }
    // ok: rust.appwrite.secret-comparison
    if secret == None || signature == PLACEHOLDER {
        return;
    }
    // ok: rust.appwrite.secret-comparison
    if secret == Some(false) || error == SIGNATURE_FAILED {
        return;
    }
    // ok: rust.appwrite.secret-comparison
    if secret.is_empty() || secret.len() != 32 {
        return;
    }
}

#[cfg(test)]
mod tests {
    fn compares() {
        // ok: rust.appwrite.secret-comparison
        assert!(created.secret == stored.secret);
    }
}
