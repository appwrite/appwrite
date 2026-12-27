fn config() {
    // ruleid: rust.appwrite.secret-env-default
    let secret = env_or("_APP_EXECUTOR_SECRET", "a-random-secret");
    // ruleid: rust.appwrite.secret-env-default
    let key = utopia_system::env_or("_APP_OPENSSL_KEY_V1", "your-secret-key").into_owned();
    // ruleid: rust.appwrite.secret-env-default
    let password = std::env::var("_APP_DB_PASS").unwrap_or_else(|_| "password".to_owned());
    // ruleid: rust.appwrite.secret-env-default
    let token = env("_APP_VCS_TOKEN").unwrap_or("token".to_owned());
    // ok: rust.appwrite.secret-env-default
    let secret = env_or("_APP_EXECUTOR_SECRET", "");
    // ok: rust.appwrite.secret-env-default
    let version = utopia_system::env_or("_APP_OPENSSL_KEY_CURRENT", "1").into_owned();
    // ok: rust.appwrite.secret-env-default
    let dsn = env_or("_APP_PWNED_PASSWORDS_DSN", "none://localhost").into_owned();
    // ok: rust.appwrite.secret-env-default
    let host = env_or("_APP_REDIS_HOST", "redis");
    // ok: rust.appwrite.secret-env-default
    let password = std::env::var("_APP_DB_PASS").unwrap_or_default();
}
