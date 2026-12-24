//! Isolated integration test verifying S3-backend behavior (`DeviceType::S3`)
//! against an in-process mock S3 server and recording Redis:
//! - `HEAD` and `GET` skip the distributed Redis object lock on remote S3.
//! - `PutObject` sends the verified `x-amz-content-sha256` with zero `HEAD` round-trips.
//! - `CopyObject` uses server-side S3 `PUT` with `x-amz-copy-source` and zero `GET` downloads.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, DefaultHooks, Platform, State};
use appwrite_s3::S3;
use aws_lc_rs::{digest, hmac};
use bytes::Bytes;
use http_body_util::BodyExt;
use time::OffsetDateTime;
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::value::list;
use utopia_database::{Attribute, Collection, Document, Value};

type Arguments = Arc<Mutex<Vec<Vec<String>>>>;

const PROJECT_ID: &str = "p1";
const KEY_SECRET: &str = "s3-backend-secret";

#[derive(Debug, Clone)]
struct RecordedS3Request {
    method: String,
    headers: HashMap<String, String>,
}

struct MockS3Controls {
    objects: Mutex<HashMap<String, Vec<u8>>>,
    next_upload: AtomicUsize,
    fail_complete_200_error: AtomicBool,
    delete_hold: Mutex<Option<(utopia_async::sync::oneshot::Sender<()>, mpsc::Receiver<()>)>>,
}

impl MockS3Controls {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            objects: Mutex::default(),
            next_upload: AtomicUsize::new(1),
            fail_complete_200_error: AtomicBool::new(false),
            delete_hold: Mutex::default(),
        })
    }
}

fn mock_s3_server(recorded: Arc<Mutex<Vec<RecordedS3Request>>>, controls: Arc<MockS3Controls>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (recorded, controls) = (recorded.clone(), controls.clone());
            std::thread::spawn(move || handle_s3_conn(stream, recorded, controls));
        }
    });

    format!("http://{addr}")
}

fn handle_s3_conn(mut stream: TcpStream, recorded: Arc<Mutex<Vec<RecordedS3Request>>>, controls: Arc<MockS3Controls>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request_line = String::new();
    match reader.read_line(&mut request_line) {
        Ok(0) | Err(_) => return,
        Ok(_) => {}
    }
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else { return };
    let Some(path) = parts.next() else { return };
    let (path_only, query_str) = path.split_once('?').unwrap_or((path, ""));
    let path_only = path_only.to_owned();
    let query_str = query_str.to_owned();

    let mut headers = HashMap::new();
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_owned();
            if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            }
            headers.insert(key, val);
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        return;
    }

    recorded.lock().unwrap().push(RecordedS3Request { method: method.to_owned(), headers: headers.clone() });

    let (status, resp_headers, resp_body): (&str, Vec<(&str, String)>, Vec<u8>) = match method {
        "POST" if query_str.contains("uploads") => {
            let id = format!("mp-{}", controls.next_upload.fetch_add(1, Ordering::Relaxed));
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><InitiateMultipartUploadResult><UploadId>{id}</UploadId></InitiateMultipartUploadResult>"
            );
            ("200 OK", vec![("Content-Type", "application/xml".into())], xml.into_bytes())
        }
        "POST" if query_str.contains("uploadId=") => {
            if controls.fail_complete_200_error.load(Ordering::Relaxed) {
                (
                    "200 OK",
                    vec![("Content-Type", "application/xml; charset=utf-8".into())],
                    b"  \n<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>OperationAborted</Code><Message>simulated assembly error</Message></Error>"
                        .to_vec(),
                )
            } else {
                controls.objects.lock().unwrap().insert(path_only.clone(), b"assembled".to_vec());
                (
                    "200 OK",
                    vec![("Content-Type", "application/xml".into())],
                    b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><CompleteMultipartUploadResult><ETag>\"mp-ok\"</ETag></CompleteMultipartUploadResult>"
                        .to_vec(),
                )
            }
        }
        "PUT" if query_str.contains("partNumber=") => ("200 OK", vec![("ETag", "\"part-1\"".into())], Vec::new()),
        "PUT" => {
            if let Some(copy_source) = headers.get("x-amz-copy-source") {
                let decoded = copy_source.replace("%2F", "/").replace("%2f", "/");
                let src_path = format!("/{}", decoded.trim_start_matches('/'));
                let data = controls.objects.lock().unwrap().get(&src_path).cloned();
                match data {
                    Some(bytes) => {
                        controls.objects.lock().unwrap().insert(path_only.clone(), bytes);
                        let xml = b" \n<?xml version=\"1.0\" encoding=\"UTF-8\"?><CopyObjectResult><ETag>\"copied\"</ETag></CopyObjectResult>".to_vec();
                        ("200 OK", vec![("Content-Type", "application/xml; charset=utf-8".into())], xml)
                    }
                    None => ("404 Not Found", vec![], b"<Error><Code>NoSuchKey</Code></Error>".to_vec()),
                }
            } else {
                controls.objects.lock().unwrap().insert(path_only.clone(), body);
                ("200 OK", vec![("ETag", "\"ok\"".into())], Vec::new())
            }
        }
        "GET" => match controls.objects.lock().unwrap().get(&path_only).cloned() {
            Some(bytes) => ("200 OK", vec![("Content-Type", "application/octet-stream".into())], bytes),
            None => ("404 Not Found", vec![], b"<Error><Code>NoSuchKey</Code></Error>".to_vec()),
        },
        "HEAD" => match controls.objects.lock().unwrap().get(&path_only).map(Vec::len) {
            Some(len) => ("200 OK", vec![("Content-Length", len.to_string())], Vec::new()),
            None => ("404 Not Found", vec![], Vec::new()),
        },
        "DELETE" => {
            let hold = controls.delete_hold.lock().unwrap().take();
            if let Some((entered_tx, release_rx)) = hold {
                let _ = entered_tx.send(());
                let _ = release_rx.recv_timeout(Duration::from_secs(5));
            }
            controls.objects.lock().unwrap().remove(&path_only);
            ("204 No Content", vec![], Vec::new())
        }
        _ => ("405 Method Not Allowed", vec![], Vec::new()),
    };

    let mut head = format!("HTTP/1.1 {status}\r\n");
    let has_cl = resp_headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
    for (k, v) in &resp_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if !has_cl {
        head.push_str(&format!("Content-Length: {}\r\n", resp_body.len()));
    }
    head.push_str("Connection: close\r\n\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&resp_body);
}

fn recording_redis(arguments: Arguments) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let kv: Arc<Mutex<HashMap<String, String>>> = Arc::default();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (arguments, kv) = (arguments.clone(), kv.clone());
            std::thread::spawn(move || redis_session(stream, arguments, kv));
        }
    });
    port
}

fn read_resp_command(reader: &mut BufReader<TcpStream>) -> Option<Vec<String>> {
    let mut header = String::new();
    if reader.read_line(&mut header).ok()? == 0 {
        return None;
    }
    let count: usize = header.trim().strip_prefix('*')?.parse().ok()?;
    let mut args = Vec::with_capacity(count);
    for _ in 0..count {
        let mut len_line = String::new();
        reader.read_line(&mut len_line).ok()?;
        let len: usize = len_line.trim().strip_prefix('$')?.parse().ok()?;
        let mut buf = vec![0u8; len + 2];
        reader.read_exact(&mut buf).ok()?;
        buf.truncate(len);
        args.push(String::from_utf8_lossy(&buf).into_owned());
    }
    Some(args)
}

fn redis_session(stream: TcpStream, arguments: Arguments, kv: Arc<Mutex<HashMap<String, String>>>) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    while let Some(args) = read_resp_command(&mut reader) {
        let cmd = args.first().map(|s| s.to_ascii_uppercase()).unwrap_or_default();
        let reply: Vec<u8> = match cmd.as_str() {
            "SET" => {
                let key = args.get(1).cloned().unwrap_or_default();
                let val = args.get(2).cloned().unwrap_or_default();
                let nx = args.iter().skip(3).any(|a| a.eq_ignore_ascii_case("NX"));
                let mut map = kv.lock().unwrap();
                if nx && map.contains_key(&key) {
                    b"$-1\r\n".to_vec()
                } else {
                    map.insert(key, val);
                    b"+OK\r\n".to_vec()
                }
            }
            "EVAL" => {
                if args.len() >= 5 {
                    let key = &args[3];
                    let expected = &args[4];
                    let mut map = kv.lock().unwrap();
                    if map.get(key) == Some(expected) {
                        map.remove(key);
                        b":1\r\n".to_vec()
                    } else {
                        b":0\r\n".to_vec()
                    }
                } else {
                    b":0\r\n".to_vec()
                }
            }
            "DEL" => {
                let mut map = kv.lock().unwrap();
                let mut removed = 0usize;
                for k in args.iter().skip(1) {
                    if map.remove(k).is_some() {
                        removed += 1;
                    }
                }
                format!(":{removed}\r\n").into_bytes()
            }
            "SADD" | "EXPIRE" | "PUBLISH" | "LPUSH" | "RPUSH" => b":1\r\n".to_vec(),
            _ => b"+OK\r\n".to_vec(),
        };
        arguments.lock().unwrap().push(args);
        if writer.write_all(&reply).is_err() {
            return;
        }
    }
}

fn db_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("appwrite-s3-backend-{}-{name}.sqlite", std::process::id()))
}

fn collection(id: &str, attrs: Vec<Attribute>) -> Collection {
    Collection::create(id, id, attrs, vec![], Some(vec!["read(\"any\")".into()]), false, Default::default()).unwrap()
}

fn sign_and_build(method: &str, path: &str, body: &[u8], extra: &[(&str, &str)]) -> utopia_http::Request {
    let now = OffsetDateTime::now_utc();
    let date = format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    let short_date = &date[..8];
    let hash = hex::encode(digest::digest(&digest::SHA256, body).as_ref());

    let mut hdrs: BTreeMap<String, String> = BTreeMap::new();
    hdrs.insert("host".into(), "cloud.appwrite.test".into());
    hdrs.insert("x-amz-content-sha256".into(), hash.clone());
    hdrs.insert("x-amz-date".into(), date.clone());
    for (k, v) in extra {
        hdrs.insert(k.to_ascii_lowercase(), (*v).to_owned());
    }

    let signed_headers: Vec<&str> = hdrs.keys().map(String::as_str).collect();
    let signed_headers_str = signed_headers.join(";");
    let mut canonical_headers = String::new();
    for (k, v) in &hdrs {
        canonical_headers.push_str(&format!("{k}:{}\n", v.trim()));
    }

    let (uri_path, query) = path.split_once('?').unwrap_or((path, ""));
    let canonical = format!("{method}\n{uri_path}\n{query}\n{canonical_headers}\n{signed_headers_str}\n{hash}");
    let scope = format!("{short_date}/us-east-1/s3/aws4_request");
    let sts = format!(
        "AWS4-HMAC-SHA256\n{date}\n{scope}\n{}",
        hex::encode(digest::digest(&digest::SHA256, canonical.as_bytes()).as_ref())
    );
    let hmac_fn = |k: &[u8], d: &[u8]| -> [u8; 32] {
        let key = hmac::Key::new(hmac::HMAC_SHA256, k);
        let tag = hmac::sign(&key, d);
        let mut out = [0u8; 32];
        out.copy_from_slice(tag.as_ref());
        out
    };
    let k_date = hmac_fn(format!("AWS4{KEY_SECRET}").as_bytes(), short_date.as_bytes());
    let k_region = hmac_fn(&k_date, b"us-east-1");
    let k_service = hmac_fn(&k_region, b"s3");
    let k_signing = hmac_fn(&k_service, b"aws4_request");
    let sig = hex::encode(hmac_fn(&k_signing, sts.as_bytes()));
    let auth = format!(
        "AWS4-HMAC-SHA256 Credential={PROJECT_ID}/{scope}, SignedHeaders={signed_headers_str}, Signature={sig}"
    );

    let mut builder = http::Request::builder().method(method).uri(path);
    for (k, v) in &hdrs {
        builder = builder.header(k.as_str(), v.as_str());
    }
    builder = builder.header("authorization", auth);
    let (parts, ()) = builder.body(()).unwrap().into_parts();
    utopia_http::Request::from_http(&parts, Bytes::copy_from_slice(body), None)
}

async fn send(platform: &Platform, req: utopia_http::Request) -> (u16, Vec<u8>) {
    let mut service = platform.clone().into_service();
    let resp = service.call(req).await.unwrap();
    let http_resp = resp.into_http();
    let status = http_resp.status().as_u16();
    let body = http_resp.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, body)
}

#[utopia_async::test]
async fn s3_backend_skips_read_lock_avoids_put_head_and_uses_server_side_copy() {
    let s3_log: Arc<Mutex<Vec<RecordedS3Request>>> = Arc::default();
    let s3_controls = MockS3Controls::new();
    let endpoint = mock_s3_server(s3_log.clone(), s3_controls.clone());
    // SAFETY: isolated test binary; configured before any storage device reads env vars.
    unsafe {
        std::env::set_var("_APP_STORAGE_DEVICE", "s3");
        std::env::set_var("_APP_STORAGE_S3_ENDPOINT", &endpoint);
        std::env::set_var("_APP_STORAGE_S3_PATH_STYLE", "enabled");
        std::env::set_var("_APP_STORAGE_S3_BUCKET", "test-bucket");
        std::env::set_var("_APP_STORAGE_S3_ACCESS_KEY", "test-access");
        std::env::set_var("_APP_STORAGE_S3_SECRET", "test-secret");
        std::env::set_var("_APP_STORAGE_S3_REGION", "us-east-1");
        std::env::set_var("_APP_STORAGE_LIMIT", "30000000");
    }

    let mut pools = HashMap::new();
    for db_name in ["console", "database_db_main"] {
        let path = db_file(db_name);
        let _ = std::fs::remove_file(&path);
        let path_str = path.to_string_lossy().into_owned();
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            db_name,
            4,
            move || {
                let p = path_str.clone();
                async move {
                    let config = utopia_database::adapter::sql::driver::Config::sqlite(&p);
                    Ok::<_, utopia_database::Error>(Pooled::new(Sql::connect(Engine::Sqlite, config).await?))
                }
            },
            1.0,
        )
        .unwrap();
        Pool::new(pool.clone()).warm().await.unwrap();
        pools.insert(db_name.to_owned(), Connections { pool });
    }

    let seed_cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let dbs = Databases::new(pools.clone(), seed_cache, "_console", filters::FILTERS_PHP, Vec::new(), Duration::ZERO);
    let platform_db = dbs.platform(Databases::unchecked()).unwrap();
    platform_db.create(None).await.unwrap();

    let mut auths_attr = Attribute::string("auths", 65535);
    auths_attr.filters = vec!["json".into()];
    let mut keys_attr = Attribute::string("keys", 65535);
    keys_attr.filters = vec!["subQueryKeys".into()];
    platform_db
        .create_collection(collection(
            "projects",
            vec![
                Attribute::string("name", 128),
                Attribute::string("database", 256),
                Attribute::string("region", 128),
                Attribute::string("teamInternalId", 64),
                Attribute::datetime("accessedAt"),
                auths_attr,
                keys_attr,
            ],
        ))
        .await
        .unwrap();
    platform_db
        .create_collection(collection(
            "keys",
            vec![
                Attribute::string("resourceType", 64),
                Attribute::string("resourceInternalId", 64),
                Attribute::string("name", 128),
                Attribute::string("secret", 512),
                Attribute::string("scopes", 1024).array(true),
                Attribute::datetime("expire"),
                Attribute::datetime("accessedAt"),
                Attribute::string("sdks", 1024).array(true),
            ],
        ))
        .await
        .unwrap();
    platform_db
        .create_collection(collection(
            "rules",
            vec![
                Attribute::string("domain", 256),
                Attribute::string("projectId", 64),
                Attribute::string("projectInternalId", 64),
            ],
        ))
        .await
        .unwrap();

    let mut proj_doc = Document::empty();
    proj_doc.put("$id", Value::from(PROJECT_ID));
    proj_doc.put("name", Value::from("S3 Backend Test"));
    proj_doc.put("database", Value::from("database_db_main"));
    proj_doc.put("region", Value::from("default"));
    proj_doc.put("auths", Value::from("{}"));
    let proj_doc = platform_db.create_document("projects", proj_doc).await.unwrap();
    let proj_seq = proj_doc.sequence().map(utopia_database::value::to_text).unwrap_or_default();

    let mut key_doc = Document::empty();
    key_doc.put("$id", Value::from("key-s3"));
    key_doc.put("resourceType", Value::from("projects"));
    key_doc.put("resourceInternalId", Value::from(proj_seq.as_str()));
    key_doc.put("name", Value::from("S3 Full Key"));
    key_doc.put("secret", Value::from(KEY_SECRET));
    key_doc.put(
        "scopes",
        list(["buckets.read", "buckets.write", "files.read", "files.write"].into_iter().map(Value::from)),
    );
    platform_db.create_document("keys", key_doc).await.unwrap();

    let mut project = appwrite_core::database::Project::empty();
    project.id = PROJECT_ID.into();
    project.sequence = proj_seq;
    project.database = "database_db_main".into();
    let proj_db = dbs.project(&project, Databases::unchecked()).unwrap();
    proj_db.create(None).await.unwrap();
    proj_db
        .create_collection(collection(
            "buckets",
            vec![
                Attribute::string("name", 128),
                Attribute::string("description", 1024),
                Attribute::boolean("enabled"),
                Attribute::boolean("fileSecurity"),
                Attribute::integer("maximumFileSize"),
                Attribute::string("allowedFileExtensions", 64).array(true),
                Attribute::string("compression", 32),
                Attribute::boolean("encryption"),
                Attribute::boolean("antivirus"),
                Attribute::boolean("transformations"),
                Attribute::boolean("stripMetadata"),
                Attribute::integer("totalSize"),
                Attribute::string("search", 16384),
            ],
        ))
        .await
        .unwrap();

    let mut bucket = Document::empty();
    bucket.put("$id", Value::from("b1"));
    bucket.put("$permissions", list(std::iter::empty()));
    bucket.put("name", Value::from("b1"));
    bucket.put("enabled", Value::Bool(true));
    bucket.put("maximumFileSize", Value::Int(10_000_000));
    bucket.put("allowedFileExtensions", list(std::iter::empty()));
    bucket.put("fileSecurity", Value::Bool(false));
    bucket.put("compression", Value::from("none"));
    bucket.put("encryption", Value::Bool(false));
    bucket.put("antivirus", Value::Bool(false));
    bucket.put("transformations", Value::Bool(true));
    bucket.put("stripMetadata", Value::Bool(false));
    bucket.put("search", Value::from("b1"));
    let created_bucket = proj_db.create_document("buckets", bucket).await.unwrap();
    let bucket_seq = created_bucket.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let files_col =
        appwrite_storage::files_collection(&format!("bucket_{bucket_seq}"), vec!["read(\"any\")".into()], false)
            .unwrap();
    proj_db.create_collection(files_col).await.unwrap();

    let redis_args: Arguments = Arc::default();
    let redis_port = recording_redis(redis_args.clone());
    let mut config = Config::from_env();
    config.edition = "cloud".into();
    config.assets = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = Duration::ZERO;
    config.usage_stats = false;

    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{redis_port}/")).unwrap();
    let conn = client.get_connection_manager().await.unwrap();
    let backends = Backends {
        cache: Arc::new(Memory::new()),
        abuse: Some(conn.clone()),
        locks: conn.clone(),
        pubsub: Some(conn.clone()),
        queue: Some(conn),
        pools,
    };
    let state = Arc::new(State::with_backends(config, Arc::new(DefaultHooks), None, backends).await.unwrap());
    let platform = Platform::new(state).module(&S3);

    // 1. PutObject: acquires Redis object lock, sends exact SHA-256 to S3, and sends ZERO HEADs.
    let body = b"hello remote s3 perf";
    let expected_sha256 = hex::encode(digest::digest(&digest::SHA256, body).as_ref());
    let (status, resp) =
        send(&platform, sign_and_build("PUT", "/v1/s3/b1/hello.txt", body, &[("content-type", "text/plain")])).await;
    assert_eq!(status, 200, "PutObject failed: {}", String::from_utf8_lossy(&resp));
    {
        let reqs = s3_log.lock().unwrap();
        assert_eq!(reqs.len(), 1, "expected only 1 S3 PUT (no HEAD): {reqs:?}");
        assert_eq!(reqs[0].method, "PUT");
        assert_eq!(reqs[0].headers.get("x-amz-content-sha256").map(String::as_str), Some(expected_sha256.as_str()));
    }
    let put_locks = redis_args
        .lock()
        .unwrap()
        .iter()
        .filter(|a| {
            a.first().is_some_and(|c| c.eq_ignore_ascii_case("SET"))
                && a.get(1).is_some_and(|k| k.starts_with("s3:object:"))
        })
        .count();
    assert_eq!(put_locks, 1, "PutObject must acquire the per-object Redis lock");

    // 2. HeadObject + GetObject on remote S3: ZERO Redis object locks acquired.
    redis_args.lock().unwrap().clear();
    s3_log.lock().unwrap().clear();
    let (head_status, _) = send(&platform, sign_and_build("HEAD", "/v1/s3/b1/hello.txt", b"", &[])).await;
    assert_eq!(head_status, 200);
    let (get_status, get_bytes) = send(&platform, sign_and_build("GET", "/v1/s3/b1/hello.txt", b"", &[])).await;
    assert_eq!(get_status, 200);
    assert_eq!(get_bytes.as_slice(), body);

    let read_locks = redis_args
        .lock()
        .unwrap()
        .iter()
        .filter(|a| {
            a.first().is_some_and(|c| c.eq_ignore_ascii_case("SET"))
                && a.get(1).is_some_and(|k| k.starts_with("s3:object:"))
        })
        .count();
    assert_eq!(read_locks, 0, "HEAD and GET on remote S3 must not acquire Redis locks");
    {
        let reqs = s3_log.lock().unwrap();
        assert_eq!(reqs.len(), 1, "expected only 1 S3 GET (HEAD reads DB only): {reqs:?}");
        assert_eq!(reqs[0].method, "GET");
    }

    // 3. CopyObject on remote S3: server-side PUT with x-amz-copy-source and ZERO GET downloads.
    s3_log.lock().unwrap().clear();
    let (copy_status, copy_resp) =
        send(&platform, sign_and_build("PUT", "/v1/s3/b1/copied.txt", b"", &[("x-amz-copy-source", "/b1/hello.txt")]))
            .await;
    assert_eq!(copy_status, 200, "CopyObject failed: {}", String::from_utf8_lossy(&copy_resp));
    {
        let reqs = s3_log.lock().unwrap();
        assert_eq!(reqs.len(), 1, "CopyObject must issue a single server-side CopyObject PUT (no GET): {reqs:?}");
        assert_eq!(reqs[0].method, "PUT");
        assert!(reqs[0].headers.contains_key("x-amz-copy-source"), "missing x-amz-copy-source: {reqs:?}");
    }

    let (get_copy_status, copied_bytes) =
        send(&platform, sign_and_build("GET", "/v1/s3/b1/copied.txt", b"", &[])).await;
    assert_eq!(get_copy_status, 200);
    assert_eq!(copied_bytes.as_slice(), body);

    // 4. CompleteMultipartUpload returning 200 OK <Error> must abort DB commit and preserve previous object!
    let (init_status, init_resp) =
        send(&platform, sign_and_build("POST", "/v1/s3/b1/hello.txt?uploads=", b"", &[])).await;
    assert_eq!(init_status, 200, "CreateMultipartUpload failed: {}", String::from_utf8_lossy(&init_resp));
    let init_xml = String::from_utf8_lossy(&init_resp);
    let uid_start = init_xml.find("<UploadId>").unwrap() + "<UploadId>".len();
    let uid_end = init_xml[uid_start..].find("</UploadId>").unwrap() + uid_start;
    let upload_id = &init_xml[uid_start..uid_end];

    let part_body = b"replacement multipart body";
    let part_etag = format!("\"{}\"", appwrite_storage::md5_hex(part_body));
    let (part_status, part_resp) = send(
        &platform,
        sign_and_build("PUT", &format!("/v1/s3/b1/hello.txt?partNumber=1&uploadId={upload_id}"), part_body, &[]),
    )
    .await;
    assert_eq!(part_status, 200, "UploadPart failed: {}", String::from_utf8_lossy(&part_resp));

    s3_controls.fail_complete_200_error.store(true, Ordering::Relaxed);
    let complete_xml = format!(
        "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>{part_etag}</ETag></Part></CompleteMultipartUpload>"
    );
    let (complete_status, _) = send(
        &platform,
        sign_and_build("POST", &format!("/v1/s3/b1/hello.txt?uploadId={upload_id}"), complete_xml.as_bytes(), &[]),
    )
    .await;
    assert_eq!(complete_status, 500, "200 OK <Error> on CompleteMultipartUpload must fail, not commit");
    s3_controls.fail_complete_200_error.store(false, Ordering::Relaxed);

    let (preserved_status, preserved_bytes) =
        send(&platform, sign_and_build("GET", "/v1/s3/b1/hello.txt", b"", &[])).await;
    assert_eq!(preserved_status, 200, "previous version must remain intact after failed multipart completion");
    assert_eq!(preserved_bytes.as_slice(), body);

    // 5. Concurrent lockless GET + HEAD while DeleteObject's S3 DELETE is in flight must return 404 (never 500/200).
    let (entered_tx, entered_rx) = utopia_async::sync::oneshot::channel();
    let (release_tx, release_rx) = mpsc::channel();
    *s3_controls.delete_hold.lock().unwrap() = Some((entered_tx, release_rx));
    let del_platform = platform.clone();
    let del_task = utopia_async::spawn(async move {
        send(&del_platform, sign_and_build("DELETE", "/v1/s3/b1/copied.txt", b"", &[])).await
    });
    utopia_async::time::timeout(Duration::from_secs(5), entered_rx)
        .await
        .expect("S3 DELETE should have started")
        .unwrap();

    let (race_head_status, _) = send(&platform, sign_and_build("HEAD", "/v1/s3/b1/copied.txt", b"", &[])).await;
    assert_eq!(race_head_status, 404, "HEAD during in-flight DELETE must see 404 (DB removed before blob)");
    let (race_get_status, race_get_body) =
        send(&platform, sign_and_build("GET", "/v1/s3/b1/copied.txt", b"", &[])).await;
    assert_eq!(
        race_get_status,
        404,
        "GET during in-flight DELETE must see 404 NoSuchKey, got: {}",
        String::from_utf8_lossy(&race_get_body)
    );
    let _ = release_tx.send(());
    let (del_status, _) = del_task.await.unwrap();
    assert_eq!(del_status, 204);

    // 6. Self-copy (`src == dst`) with REPLACE metadata updates cleanly; missing source blob maps to 404 NoSuchKey.
    let (self_copy_status, self_copy_resp) = send(
        &platform,
        sign_and_build(
            "PUT",
            "/v1/s3/b1/hello.txt",
            b"",
            &[
                ("x-amz-copy-source", "/b1/hello.txt"),
                ("x-amz-metadata-directive", "REPLACE"),
                ("x-amz-meta-tag", "v2"),
            ],
        ),
    )
    .await;
    assert_eq!(self_copy_status, 200, "self-copy failed: {}", String::from_utf8_lossy(&self_copy_resp));
    let (after_self_status, after_self_bytes) =
        send(&platform, sign_and_build("GET", "/v1/s3/b1/hello.txt", b"", &[])).await;
    assert_eq!(after_self_status, 200);
    assert_eq!(after_self_bytes.as_slice(), body);

    // Wipe backend S3 blobs so source blob is gone while DB row still exists -> CopyObject must return 404 (not 500).
    s3_controls.objects.lock().unwrap().clear();
    let (missing_copy_status, missing_copy_body) = send(
        &platform,
        sign_and_build("PUT", "/v1/s3/b1/copy-from-missing.txt", b"", &[("x-amz-copy-source", "/b1/hello.txt")]),
    )
    .await;
    assert_eq!(
        missing_copy_status,
        404,
        "CopyObject from missing S3 blob must return 404 NoSuchKey, got: {}",
        String::from_utf8_lossy(&missing_copy_body)
    );

    for db_name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(db_file(db_name));
    }
}
