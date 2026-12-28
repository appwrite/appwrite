//! Storage file reads (`download`, `view`, `preview`) go straight to a single
//! `GET` without issuing a redundant `HEAD` (`exists()`) round-trip first, and
//! map a missing object directly to `404 storage_file_not_found`.
mod support;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use support::{ADA, Commands, fake_redis, platform, pools, raw, remove_databases, seed};
use utopia_database::{Collection, Document, Value};

#[utopia_async::test]
async fn missing_object_returns_storage_file_not_found_with_single_get_and_no_head() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let methods: Arc<Mutex<Vec<String>>> = Arc::default();
    let status_code = Arc::new(std::sync::atomic::AtomicU16::new(404));
    let seen = methods.clone();
    let code_for_server = status_code.clone();
    // SAFETY: this is the only test in this process, before starting the servers.
    unsafe {
        std::env::set_var("_APP_STORAGE_DEVICE", "s3");
        std::env::set_var("_APP_STORAGE_S3_ENDPOINT", format!("http://{}", listener.local_addr().unwrap()));
        std::env::set_var("_APP_STORAGE_S3_PATH_STYLE", "enabled");
        std::env::set_var("_APP_STORAGE_S3_BUCKET", "test");
        std::env::set_var("_APP_STORAGE_S3_ACCESS_KEY", "fixture");
        std::env::set_var("_APP_STORAGE_S3_SECRET", "fixture");
        std::env::set_var("_APP_STORAGE_S3_REGION", "us-east-1");
    }
    std::thread::spawn(move || {
        for mut socket in listener.incoming().flatten() {
            let mut lines = BufReader::new(&socket).lines().map_while(Result::ok);
            let Some(request) = lines.next() else { continue };
            while lines.next().is_some_and(|line| !line.is_empty()) {}
            if let Some(method) = request.split_whitespace().next() {
                seen.lock().unwrap().push(method.to_owned());
            }
            if code_for_server.load(std::sync::atomic::Ordering::Relaxed) == 403 {
                let body = "<Error><Code>AccessDenied</Code><Message>Access Denied</Message></Error>";
                write!(
                    socket,
                    "HTTP/1.1 403 Forbidden\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            } else {
                let body = "<Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message></Error>";
                write!(
                    socket,
                    "HTTP/1.1 404 Not Found\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        }
    });

    let pools = pools("missing-object").await;
    let (_, db) = seed(&pools).await;
    let cache = Collection::create("cache", "Cache", vec![], vec![], None, false, Default::default()).unwrap();
    db.create_collection(cache).await.unwrap();
    let platform = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;

    for action in ["download", "view", "preview"] {
        methods.lock().unwrap().clear();
        let path = format!("/v1/storage/buckets/public/files/a/{action}");
        let answer = raw(&platform, "GET", &path, &[ADA]).await;
        assert_eq!((answer.status, answer.kind().as_str()), (404, "storage_file_not_found"), "{path}");
        assert_eq!(methods.lock().unwrap().as_slice(), &["GET"], "{path} should issue a single GET and no HEAD");
    }

    // Above the read buffer, the first streamed chunk still maps 404 cleanly with no HEAD.
    methods.lock().unwrap().clear();
    let mut large = Document::default();
    large.put("sizeOriginal", Value::Int(25_000_000));
    db.update_document("bucket_1", "b", large).await.unwrap();
    let answer = raw(&platform, "GET", "/v1/storage/buckets/public/files/b/download", &[ADA]).await;
    assert_eq!((answer.status, answer.kind().as_str()), (404, "storage_file_not_found"));
    assert_eq!(methods.lock().unwrap().as_slice(), &["GET"]);

    // Valid byte range on a missing object still returns 404 storage_file_not_found with no HEAD.
    for action in ["download", "view"] {
        methods.lock().unwrap().clear();
        let path = format!("/v1/storage/buckets/public/files/b/{action}");
        let answer = raw(&platform, "GET", &path, &[ADA, ("range", "bytes=0-99")]).await;
        assert_eq!((answer.status, answer.kind().as_str()), (404, "storage_file_not_found"), "{path}");
        assert_eq!(methods.lock().unwrap().as_slice(), &["GET"]);
    }

    // Non-404 backend errors (e.g. 403 AccessDenied) must NOT collapse into 404 storage_file_not_found.
    status_code.store(403, std::sync::atomic::Ordering::Relaxed);
    methods.lock().unwrap().clear();
    let answer = raw(&platform, "GET", "/v1/storage/buckets/public/files/a/download", &[ADA]).await;
    assert_eq!(answer.status, 500, "403 AccessDenied must stay 500, not 404");
    assert_eq!(methods.lock().unwrap().as_slice(), &["GET"]);

    remove_databases("missing-object");
}
