//! An S3 object can disappear between the file action's exists() and its read.
mod support;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Arc;

use support::{ADA, Commands, fake_redis, platform, pools, raw, remove_databases, seed};
use utopia_database::{Collection, Document, Value};

#[utopia_async::test]
async fn a_missing_object_before_and_after_the_existence_check() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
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
            // Only b exists at HEAD time. Neither file is available at GET time.
            let status =
                if request.starts_with("HEAD ") && request.contains("/public/b ") { "200 OK" } else { "404 Not Found" };
            write!(socket, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        }
    });

    let pools = pools("missing-object").await;
    let (_, db) = seed(&pools).await;
    let cache = Collection::create("cache", "Cache", vec![], vec![], None, false, Default::default()).unwrap();
    db.create_collection(cache).await.unwrap();
    let platform = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;
    for (id, kind) in [("a", "storage_file_not_found"), ("b", "general_unknown")] {
        for action in ["download", "view", "preview"] {
            let path = format!("/v1/storage/buckets/public/files/{id}/{action}");
            let answer = raw(&platform, "GET", &path, &[ADA]).await;
            assert_eq!((answer.status, answer.kind().as_str()), (404, kind), "{path}");
            if id == "b" {
                let body: serde_json::Value = serde_json::from_slice(&answer.body).unwrap();
                assert_eq!(body["message"], "File not found", "{path}");
            }
        }
    }

    // Above the read buffer, the first chunk still decides the HTTP response.
    let mut large = Document::default();
    large.put("sizeOriginal", Value::Int(25_000_000));
    db.update_document("bucket_1", "b", large).await.unwrap();
    let answer = raw(&platform, "GET", "/v1/storage/buckets/public/files/b/download", &[ADA]).await;
    assert_eq!((answer.status, answer.kind().as_str()), (404, "general_unknown"));
    remove_databases("missing-object");
}
