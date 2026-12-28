//! What authenticating a session costs as the user's stored sessions grow.
//!
//! `cargo run --release -p appwrite-core --example auth_sessions_bench [iterations]`
//!
//! Builds a user document with 1, 100 and 1000 email sessions and times the
//! steps every session request runs on it: the typed user (`User::from`),
//! `session_verify` for the last session's secret (the worst case: every
//! session is looked at), and `User::roles`. Each line is the best of five
//! runs, in microseconds per call.

use std::hint::black_box;
use std::time::Instant;

use appwrite_core::auth::session_verify;
use appwrite_core::database::documents::User;
use utopia_database::{Document, Value};

// The allocator the server runs with.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const SIZES: [usize; 3] = [1, 100, 1000];

fn sha256_hex(secret: &str) -> String {
    php_std::string::hash(b"sha256", secret.as_bytes()).expect("sha256")
}

fn session(i: usize) -> Document {
    let mut d = Document::default();
    let put = |d: &mut Document, k: &str, v: &str| {
        d.put(k, Value::from(v));
    };
    put(&mut d, "$id", &format!("session{i:05}"));
    put(&mut d, "$createdAt", "2026-01-01T00:00:00.000+00:00");
    put(&mut d, "$updatedAt", "2026-01-01T00:00:00.000+00:00");
    put(&mut d, "userId", "user1");
    put(&mut d, "expire", "2099-01-01T00:00:00.000+00:00");
    put(&mut d, "provider", "email");
    put(&mut d, "providerUid", "user@example.com");
    put(&mut d, "secret", &sha256_hex(&format!("secret{i}")));
    put(&mut d, "userAgent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36");
    put(&mut d, "ip", "127.0.0.1");
    for (k, v) in [
        ("osCode", "LIN"),
        ("osName", "GNU/Linux"),
        ("osVersion", ""),
        ("clientType", "browser"),
        ("clientCode", "CH"),
        ("clientName", "Chrome"),
        ("clientVersion", "120.0"),
        ("clientEngine", "Blink"),
        ("clientEngineVersion", "120.0"),
        ("deviceName", "desktop"),
        ("deviceBrand", ""),
        ("deviceModel", ""),
        ("countryCode", "--"),
    ] {
        put(&mut d, k, v);
    }
    d.put("factors", utopia_database::value::list([Value::from("email")]));
    d
}

fn user(sessions: usize) -> Document {
    let mut d = Document::default();
    d.put("$id", Value::from("user1"));
    d.put("$sequence", Value::from("1"));
    d.put("email", Value::from("user@example.com"));
    d.put("emailVerification", Value::from(true));
    d.put("sessions", utopia_database::value::list((0..sessions).map(|i| Value::from(session(i)))));
    d
}

/// The best of five runs of `iterations` calls, in microseconds per call.
fn time(iterations: u32, mut f: impl FnMut()) -> f64 {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..iterations {
                f();
            }
            start.elapsed().as_secs_f64() * 1e6 / f64::from(iterations)
        })
        .fold(f64::INFINITY, f64::min)
}

fn main() {
    let iterations: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(200);
    println!("{:>9} {:>14} {:>18} {:>12}", "sessions", "User::from µs", "session_verify µs", "roles µs");
    for n in SIZES {
        let document = user(n);
        let typed = User::from(&document);
        let secret = format!("secret{}", n - 1);
        assert_eq!(session_verify(&typed.sessions, &secret, None).map(|s| s.id), Some(format!("session{:05}", n - 1)));
        let from = time(iterations, || {
            black_box(User::from(black_box(&document)));
        });
        let verify = time(iterations, || {
            black_box(session_verify(black_box(&typed.sessions), black_box(&secret), None));
        });
        let roles = time(iterations, || {
            black_box(black_box(&typed).roles());
        });
        println!("{n:>9} {from:>14.2} {verify:>18.2} {roles:>12.2}");
    }
}
