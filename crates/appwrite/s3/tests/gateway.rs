//! End-to-end integration tests for the Rust S3 gateway (`/v1/s3` and `/v1/s3/*`)
//! over real SQLite, local filesystem storage, in-memory cache, and a recording
//! Redis server (for distributed locks, deletes, audits, realtime and usage).

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BoxFuture, Context, DefaultHooks, Hooks, Platform, ProjectPhase, State};
use appwrite_core::{Error, ErrorType};
use appwrite_s3::S3;
use aws_lc_rs::{digest, hmac};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::{Map, Value as Json};
use time::OffsetDateTime;
use tower::Service;
use utopia_cache::{Adapter, Memory};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::value::list;
use utopia_database::{Attribute, Collection, Document, Value};

type Arguments = Arc<Mutex<Vec<Vec<String>>>>;

const PROJECT_ID: &str = "p1";
const KEY_SECRET: &str = "s3-integration-secret";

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

fn redis_session(stream: TcpStream, arguments: Arguments, kv: Arc<Mutex<HashMap<String, String>>>) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let Some(Ok(count)) = line.trim_end().strip_prefix('*').map(str::parse::<usize>) else {
            return;
        };
        let mut args = Vec::with_capacity(count);
        for _ in 0..count {
            line.clear();
            reader.read_line(&mut line).unwrap();
            let length: usize = line.trim_end().trim_start_matches('$').parse().unwrap();
            let mut arg = vec![0; length + 2];
            reader.read_exact(&mut arg).unwrap();
            arg.truncate(length);
            args.push(String::from_utf8_lossy(&arg).into_owned());
        }
        let name = args.first().map(|a| a.to_uppercase()).unwrap_or_default();
        let reply: Vec<u8> = match name.as_str() {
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
            "GET" => {
                let key = args.get(1).map(String::as_str).unwrap_or("");
                match kv.lock().unwrap().get(key) {
                    Some(v) => format!("${}\r\n{v}\r\n", v.len()).into_bytes(),
                    None => b"$-1\r\n".to_vec(),
                }
            }
            "EVAL" => {
                let script = args.get(1).map(String::as_str).unwrap_or("");
                let key = args.get(3).map(String::as_str).unwrap_or("");
                let token = args.get(4).map(String::as_str).unwrap_or("");
                let mut map = kv.lock().unwrap();
                if map.get(key).map(String::as_str) == Some(token) {
                    if script.contains("del") {
                        map.remove(key);
                    }
                    b":1\r\n".to_vec()
                } else {
                    b":0\r\n".to_vec()
                }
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

fn messages(arguments: &Arguments, command: &str, key: &str) -> Vec<Json> {
    arguments
        .lock()
        .unwrap()
        .iter()
        .filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case(command) && args[1] == key)
        .filter_map(|args| serde_json::from_str(&args[2]).ok())
        .collect()
}

/// In-memory cache adapter that supports hash fields (`save`/`load`/`list`/`purge`),
/// matching Redis's `HSET`/`HGET`/`HKEYS`/`HDEL` semantics used by S3 multipart state.
#[derive(Default)]
struct HashMemory {
    data: Mutex<HashMap<String, HashMap<String, php_std::types::Value>>>,
}

impl Adapter for HashMemory {
    async fn load(&self, key: &str, _ttl: i64, hash: &str) -> utopia_cache::Result<Option<php_std::types::Value>> {
        let field = if hash.is_empty() { key } else { hash };
        Ok(self.data.lock().unwrap().get(key).and_then(|m| m.get(field)).cloned())
    }

    async fn save(&self, key: &str, data: &php_std::types::Value, hash: &str, _ttl: i64) -> utopia_cache::Result<bool> {
        let field = if hash.is_empty() { key } else { hash };
        self.data.lock().unwrap().entry(key.to_owned()).or_default().insert(field.to_owned(), data.clone());
        Ok(true)
    }

    async fn touch(&self, _key: &str, _hash: &str) -> utopia_cache::Result<bool> {
        Ok(true)
    }

    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        Ok(self.data.lock().unwrap().get(key).map(|m| m.keys().cloned().collect()).unwrap_or_default())
    }

    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        let mut map = self.data.lock().unwrap();
        if hash.is_empty() {
            Ok(map.remove(key).is_some())
        } else {
            Ok(map.get_mut(key).is_some_and(|m| m.remove(hash).is_some()))
        }
    }

    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.data.lock().unwrap().clear();
        Ok(true)
    }

    async fn ping(&self) -> utopia_cache::Result<bool> {
        Ok(true)
    }

    async fn size(&self) -> utopia_cache::Result<i64> {
        Ok(self.data.lock().unwrap().len() as i64)
    }

    fn name(&self, _key: Option<&str>) -> &str {
        "hash-memory"
    }
}

struct TestEnv {
    name: String,
    platform: Platform,
    args: Arguments,
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        for db in ["console", "database_db_main"] {
            let _ = std::fs::remove_file(db_file(&self.name, db));
        }
    }
}

fn db_file(test: &str, name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("appwrite-s3-{}-{test}-{name}.sqlite", std::process::id()))
}

fn uploads_root() -> PathBuf {
    static INIT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    INIT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("appwrite-s3-uploads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: initialized once before any storage device reads `_APP_RUST_STORAGE_UPLOADS`.
        unsafe {
            std::env::set_var("_APP_RUST_STORAGE_UPLOADS", &dir);
            std::env::set_var("_APP_STORAGE_DEVICE", "local");
            std::env::set_var("_APP_STORAGE_LIMIT", "30000000");
        }
        dir
    })
    .clone()
}

fn collection(id: &str, attrs: Vec<Attribute>) -> Collection {
    Collection::create(id, id, attrs, vec![], Some(vec!["read(\"any\")".into()]), false, Default::default()).unwrap()
}

async fn setup(name: &str, hooks: Arc<dyn Hooks>) -> TestEnv {
    let _uploads_dir = uploads_root();

    let mut pools = HashMap::new();
    for db_name in ["console", "database_db_main"] {
        let path = db_file(name, db_name);
        let _ = std::fs::remove_file(&path);
        let path_str = path.to_string_lossy().into_owned();
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            db_name,
            1,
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
    proj_doc.put("name", Value::from("S3 Test"));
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

    // Seed an encrypted bucket to verify S3 refuses encrypted buckets.
    let mut enc = Document::empty();
    enc.put("$id", Value::from("encrypted-bucket"));
    enc.put("name", Value::from("encrypted-bucket"));
    enc.put("enabled", Value::Bool(true));
    enc.put("encryption", Value::Bool(true));
    enc.put("compression", Value::from("none"));
    enc.put("stripMetadata", Value::Bool(false));
    enc.put("fileSecurity", Value::Bool(false));
    enc.put("maximumFileSize", Value::Int(0));
    enc.put("allowedFileExtensions", list(std::iter::empty()));
    enc.put("antivirus", Value::Bool(false));
    enc.put("transformations", Value::Bool(true));
    enc.put("search", Value::from("encrypted-bucket"));
    proj_db.create_document("buckets", enc).await.unwrap();

    // Seed a public S3-compatible bucket (with read("any")) to assert realtime event delivery.
    let mut pub_b = Document::empty();
    pub_b.put("$id", Value::from("public-s3"));
    pub_b.put("$permissions", list([Value::from("read(\"any\")")]));
    pub_b.put("name", Value::from("public-s3"));
    pub_b.put("enabled", Value::Bool(true));
    pub_b.put("encryption", Value::Bool(false));
    pub_b.put("compression", Value::from("none"));
    pub_b.put("stripMetadata", Value::Bool(false));
    pub_b.put("fileSecurity", Value::Bool(false));
    pub_b.put("maximumFileSize", Value::Int(0));
    pub_b.put("allowedFileExtensions", list(std::iter::empty()));
    pub_b.put("antivirus", Value::Bool(false));
    pub_b.put("transformations", Value::Bool(true));
    pub_b.put("search", Value::from("public-s3"));
    let pub_b = proj_db.create_document("buckets", pub_b).await.unwrap();
    let pub_seq = pub_b.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let pub_col =
        appwrite_storage::files_collection(&format!("bucket_{pub_seq}"), vec!["read(\"any\")".into()], false).unwrap();
    proj_db.create_collection(pub_col).await.unwrap();

    let args = Arguments::default();
    let redis_port = recording_redis(args.clone());

    let mut config = Config::from_env();
    config.edition = "cloud".into();
    config.assets = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = Duration::ZERO;
    config.usage_stats = true;

    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{redis_port}/")).unwrap();
    let conn = client.get_connection_manager().await.unwrap();
    let backends = Backends {
        cache: Arc::new(HashMemory::default()),
        abuse: Some(conn.clone()),
        locks: conn.clone(),
        pubsub: Some(conn.clone()),
        queue: Some(conn),
        pools,
    };
    let state = Arc::new(State::with_backends(config, hooks, None, backends).await.unwrap());
    let platform = Platform::new(state).module(&S3);

    TestEnv { name: name.to_owned(), platform, args }
}

struct Answer {
    status: u16,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl Answer {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    fn header(&self, name: &str) -> String {
        self.headers.get(&name.to_ascii_lowercase()).cloned().unwrap_or_default()
    }
}

fn sign_and_build(
    method: &str,
    path: &str,
    query: &str,
    body: &[u8],
    payload_hash: Option<&str>,
    extra: &[(&str, &str)],
) -> utopia_http::Request {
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
    let hash =
        payload_hash.map(str::to_owned).unwrap_or_else(|| hex::encode(digest::digest(&digest::SHA256, body).as_ref()));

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

    let mut query_pairs: Vec<(String, String)> = if query.is_empty() {
        Vec::new()
    } else {
        query
            .split('&')
            .map(|p| {
                let (k, v) = p.split_once('=').unwrap_or((p, ""));
                let dk = String::from_utf8_lossy(&php_std::encoding::rawurldecode(k.as_bytes())).into_owned();
                let dv = String::from_utf8_lossy(&php_std::encoding::rawurldecode(v.as_bytes())).into_owned();
                (php_std::encoding::rawurlencode(dk.as_bytes()), php_std::encoding::rawurlencode(dv.as_bytes()))
            })
            .collect()
    };
    query_pairs.sort();
    let canonical_query = query_pairs.into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&");

    let canonical = format!("{method}\n{path}\n{canonical_query}\n{canonical_headers}\n{signed_headers_str}\n{hash}");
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

    let target = if query.is_empty() { path.to_owned() } else { format!("{path}?{query}") };
    let mut builder = http::Request::builder().method(method).uri(target);
    for (k, v) in &hdrs {
        builder = builder.header(k.as_str(), v.as_str());
    }
    builder = builder.header("authorization", auth);
    let (parts, ()) = builder.body(()).unwrap().into_parts();
    utopia_http::Request::from_http(&parts, Bytes::copy_from_slice(body), None)
}

async fn send(platform: &Platform, req: utopia_http::Request) -> Answer {
    let mut service = platform.clone().into_service();
    let resp = service.call(req).await.unwrap();
    let http_resp = resp.into_http();
    let status = http_resp.status().as_u16();
    let mut headers = HashMap::new();
    for (k, v) in http_resp.headers() {
        headers.insert(k.as_str().to_ascii_lowercase(), v.to_str().unwrap_or("").to_owned());
    }
    let body = http_resp.into_body().collect().await.unwrap().to_bytes().to_vec();
    Answer { status, headers, body }
}

#[utopia_async::test]
async fn full_s3_bucket_object_copy_batch_delete_and_multipart_lifecycle() {
    let env = setup("full_lifecycle", Arc::new(DefaultHooks)).await;

    // 1. CreateBucket without X-Appwrite-Project (resolved from SigV4 Credential!).
    let res = send(&env.platform, sign_and_build("PUT", "/v1/s3/media", "", b"", None, &[])).await;
    assert_eq!(res.status, 200, "create bucket failed: {}", res.text());
    assert!(res.header("access-control-expose-headers").contains("x-amz-meta-content-length"));
    assert_eq!(res.header("server"), "Appwrite");
    assert_eq!(res.header("x-content-type-options"), "nosniff");

    // Duplicate bucket -> 409 BucketAlreadyOwnedByYou.
    let dup = send(&env.platform, sign_and_build("PUT", "/v1/s3/media", "", b"", None, &[])).await;
    assert_eq!(dup.status, 409);
    assert!(dup.text().contains("<Code>BucketAlreadyOwnedByYou</Code>"));

    // Encrypted bucket refused -> 400 InvalidRequest.
    let enc = send(&env.platform, sign_and_build("HEAD", "/v1/s3/encrypted-bucket", "", b"", None, &[])).await;
    assert_eq!(enc.status, 400);
    assert!(enc.text().contains("<Code>InvalidRequest</Code>"));

    // ListBuckets + HeadBucket + Location + ACL.
    let list_b = send(&env.platform, sign_and_build("GET", "/v1/s3", "", b"", None, &[])).await;
    assert_eq!(list_b.status, 200);
    assert!(list_b.text().contains("<Name>media</Name>"));

    let head_b = send(&env.platform, sign_and_build("HEAD", "/v1/s3/media", "", b"", None, &[])).await;
    assert_eq!(head_b.status, 200);
    assert!(head_b.body.is_empty());

    let loc = send(&env.platform, sign_and_build("GET", "/v1/s3/media", "location=", b"", None, &[])).await;
    assert_eq!(loc.status, 200);
    assert!(loc.text().contains("<LocationConstraint></LocationConstraint>"));

    // 2. PutObject using aws-chunked framing + CRC32 trailer + custom metadata.
    let payload_plain = b"hello world from s3 rust gateway! ".repeat(80);
    let crc = STANDARD.encode(crc32fast::hash(&payload_plain).to_be_bytes());
    let mut framed = format!("{:x}\r\n", payload_plain.len()).into_bytes();
    framed.extend_from_slice(&payload_plain);
    framed.extend_from_slice(format!("\r\n0\r\nx-amz-checksum-crc32:{crc}\r\n\r\n").as_bytes());
    let decoded_len = payload_plain.len().to_string();

    let put = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/media/docs/hello.txt",
            "",
            &framed,
            Some("STREAMING-UNSIGNED-PAYLOAD-TRAILER"),
            &[
                ("content-encoding", "aws-chunked"),
                ("x-amz-decoded-content-length", &decoded_len),
                ("x-amz-meta-author", "luke"),
                ("cache-control", "max-age=120"),
            ],
        ),
    )
    .await;
    assert_eq!(put.status, 200, "put failed: {}", put.text());
    let etag = put.header("etag");
    assert!(!etag.is_empty());

    // 3. GetObject with Accept-Encoding: gzip MUST return uncompressed raw bytes!
    let get = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/media/docs/hello.txt", "", b"", None, &[("accept-encoding", "gzip")]),
    )
    .await;
    assert_eq!(get.status, 200);
    assert_eq!(get.body, payload_plain);
    assert_eq!(get.header("content-encoding"), "");
    assert_eq!(get.header("etag"), etag);
    assert_eq!(get.header("x-amz-meta-author"), "luke");
    assert_eq!(get.header("cache-control"), "max-age=120");
    assert_eq!(get.header("content-security-policy"), "script-src 'none';");
    assert!(get.header("content-disposition").starts_with("attachment;"));

    // Range GET -> 206 Partial Content.
    let ranged = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/media/docs/hello.txt", "", b"", None, &[("range", "bytes=0-4")]),
    )
    .await;
    assert_eq!(ranged.status, 206);
    assert_eq!(ranged.body, b"hello");
    assert_eq!(ranged.header("content-range"), format!("bytes 0-4/{}", payload_plain.len()));

    // If-None-Match -> 304.
    let not_mod = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/media/docs/hello.txt", "", b"", None, &[("if-none-match", &etag)]),
    )
    .await;
    assert_eq!(not_mod.status, 304);
    assert!(not_mod.body.is_empty());

    // If-Match mismatch -> 412 PreconditionFailed XML.
    let pre = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/media/docs/hello.txt", "", b"", None, &[("if-match", "\"wrong\"")]),
    )
    .await;
    assert_eq!(pre.status, 412);
    assert!(pre.text().contains("<Code>PreconditionFailed</Code>"));

    // HEAD Object + Fastly GET ?x-id=HeadObject.
    let head = send(&env.platform, sign_and_build("HEAD", "/v1/s3/media/docs/hello.txt", "", b"", None, &[])).await;
    assert_eq!(head.status, 200);
    assert!(head.body.is_empty());
    assert_eq!(head.header("content-length"), payload_plain.len().to_string());

    let fastly_head =
        send(&env.platform, sign_and_build("GET", "/v1/s3/media/docs/hello.txt", "x-id=HeadObject", b"", None, &[]))
            .await;
    assert_eq!(fastly_head.status, 200);
    assert!(fastly_head.body.is_empty());
    assert_eq!(fastly_head.header("x-amz-meta-content-length"), payload_plain.len().to_string());

    // 4. PutObject with invalid form-urlencoded binary body must NOT be declined by lifecycle.
    let bin = [0xFFu8, 0x00, 0xFE, 0x80];
    let form_put = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/media/raw.bin",
            "",
            &bin,
            None,
            &[("content-type", "application/x-www-form-urlencoded")],
        ),
    )
    .await;
    assert_eq!(form_put.status, 200, "binary form body failed: {}", form_put.text());

    // 5. CopyObject preserving + replacing metadata.
    let copy = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/media/docs/copy.txt",
            "",
            b"",
            None,
            &[
                ("x-amz-copy-source", "/media/docs/hello.txt"),
                ("x-amz-metadata-directive", "REPLACE"),
                ("x-amz-meta-copied", "yes"),
            ],
        ),
    )
    .await;
    assert_eq!(copy.status, 200, "copy failed: {}", copy.text());
    assert!(copy.text().contains("<CopyObjectResult>"));

    let copied = send(&env.platform, sign_and_build("GET", "/v1/s3/media/docs/copy.txt", "", b"", None, &[])).await;
    assert_eq!(copied.status, 200);
    assert_eq!(copied.body, payload_plain);
    assert_eq!(copied.header("x-amz-meta-copied"), "yes");
    assert_eq!(copied.header("x-amz-meta-author"), "");

    // 6. ListObjectsV2 with delimiter & prefix.
    let list2 =
        send(&env.platform, sign_and_build("GET", "/v1/s3/media", "list-type=2&delimiter=%2F", b"", None, &[])).await;
    assert_eq!(list2.status, 200);
    let list_xml = list2.text();
    assert!(list_xml.contains("<Prefix>docs/</Prefix>"), "{list_xml}");
    assert!(list_xml.contains("<Key>raw.bin</Key>"), "{list_xml}");

    // 7. Multipart upload: initiate -> list uploads -> upload 2 parts -> list parts -> complete -> read back!
    let init = send(
        &env.platform,
        sign_and_build(
            "POST",
            "/v1/s3/media/mp/assembled.txt",
            "uploads=",
            b"",
            None,
            &[("content-type", "text/plain")],
        ),
    )
    .await;
    assert_eq!(init.status, 200, "init mp failed: {}", init.text());
    let init_xml = init.text();
    let upload_id = init_xml.split("<UploadId>").nth(1).unwrap().split("</UploadId>").next().unwrap().to_owned();

    let uploads = send(&env.platform, sign_and_build("GET", "/v1/s3/media", "uploads=", b"", None, &[])).await;
    assert_eq!(uploads.status, 200);
    assert!(uploads.text().contains(&upload_id));

    let p1 = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/media/mp/assembled.txt",
            &format!("partNumber=1&uploadId={upload_id}"),
            b"part-one-",
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(p1.status, 200, "part 1 failed: {}", p1.text());
    let etag1 = p1.header("etag");

    let p2 = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/media/mp/assembled.txt",
            &format!("partNumber=2&uploadId={upload_id}"),
            b"part-two",
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(p2.status, 200, "part 2 failed: {}", p2.text());
    let etag2 = p2.header("etag");

    let parts_resp = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/media/mp/assembled.txt", &format!("uploadId={upload_id}"), b"", None, &[]),
    )
    .await;
    assert_eq!(parts_resp.status, 200);
    assert!(parts_resp.text().contains("<PartNumber>1</PartNumber>"));
    assert!(parts_resp.text().contains("<PartNumber>2</PartNumber>"));

    let complete_xml = format!(
        "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>{etag1}</ETag></Part><Part><PartNumber>2</PartNumber><ETag>{etag2}</ETag></Part></CompleteMultipartUpload>"
    );
    let complete = send(
        &env.platform,
        sign_and_build(
            "POST",
            "/v1/s3/media/mp/assembled.txt",
            &format!("uploadId={upload_id}"),
            complete_xml.as_bytes(),
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(complete.status, 200, "complete mp failed: {}", complete.text());
    assert!(complete.text().contains("<CompleteMultipartUploadResult>"));

    let assembled =
        send(&env.platform, sign_and_build("GET", "/v1/s3/media/mp/assembled.txt", "", b"", None, &[])).await;
    assert_eq!(assembled.status, 200);
    assert_eq!(assembled.body, b"part-one-part-two");

    // 8. DeleteBucket while non-empty -> 409 BucketNotEmpty.
    let del_busy = send(&env.platform, sign_and_build("DELETE", "/v1/s3/media", "", b"", None, &[])).await;
    assert_eq!(del_busy.status, 409);
    assert!(del_busy.text().contains("<Code>BucketNotEmpty</Code>"));

    // 9. Batch DeleteObjects + single DeleteObject -> empty bucket -> DeleteBucket 204!
    let batch_xml = b"<Delete><Object><Key>docs/hello.txt</Key></Object><Object><Key>docs/copy.txt</Key></Object><Object><Key>raw.bin</Key></Object></Delete>";
    let batch = send(&env.platform, sign_and_build("POST", "/v1/s3/media", "delete=", batch_xml, None, &[])).await;
    assert_eq!(batch.status, 200, "batch delete failed: {}", batch.text());
    assert!(batch.text().contains("<Key>docs/hello.txt</Key>"));
    assert!(batch.text().contains("<Key>raw.bin</Key>"));

    let del_mp =
        send(&env.platform, sign_and_build("DELETE", "/v1/s3/media/mp/assembled.txt", "", b"", None, &[])).await;
    assert_eq!(del_mp.status, 204);

    let del_bucket = send(&env.platform, sign_and_build("DELETE", "/v1/s3/media", "", b"", None, &[])).await;
    assert_eq!(del_bucket.status, 204);

    // 10. Put + overwrite + delete on `public-s3` (with read("any")) emits realtime events + reclaim delete.
    let pub_put = send(&env.platform, sign_and_build("PUT", "/v1/s3/public-s3/note.txt", "", b"v1", None, &[])).await;
    assert_eq!(pub_put.status, 200);
    let pub_put2 = send(&env.platform, sign_and_build("PUT", "/v1/s3/public-s3/note.txt", "", b"v2", None, &[])).await;
    assert_eq!(pub_put2.status, 200);
    let pub_del = send(&env.platform, sign_and_build("DELETE", "/v1/s3/public-s3/note.txt", "", b"", None, &[])).await;
    assert_eq!(pub_del.status, 204);

    // Wait briefly for background shutdown tasks to publish queues/realtime.
    utopia_async::sleep(Duration::from_millis(80)).await;

    let audits = messages(&env.args, "LPUSH", "utopia-queue.queue.v1-audits");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "bucket.create"), "{audits:?}");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "file.create"), "{audits:?}");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "file.update"), "{audits:?}");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "file.delete"), "{audits:?}");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "bucket.delete"), "{audits:?}");

    let deletes = messages(&env.args, "LPUSH", "utopia-queue.queue.v1-deletes");
    assert!(deletes.iter().any(|m| m["payload"]["type"] == "cacheByResource"), "{deletes:?}");
    assert!(deletes.iter().any(|m| m["payload"]["type"] == "files"), "{deletes:?}");

    let realtime = messages(&env.args, "PUBLISH", "realtime");
    assert!(
        realtime.iter().any(|m| m["data"]["events"]
            .as_array()
            .is_some_and(|e| e.iter().any(|v| v.as_str().unwrap_or("").ends_with(".create")))),
        "expected realtime create event: {realtime:?}"
    );
    assert!(
        realtime.iter().any(|m| m["data"]["events"]
            .as_array()
            .is_some_and(|e| e.iter().any(|v| v.as_str().unwrap_or("").ends_with(".update")))),
        "expected realtime update event: {realtime:?}"
    );
    assert!(
        realtime.iter().any(|m| m["data"]["events"]
            .as_array()
            .is_some_and(|e| e.iter().any(|v| v.as_str().unwrap_or("").ends_with(".delete")))),
        "expected realtime delete event: {realtime:?}"
    );
}

struct BlockingHooks;
impl Hooks for BlockingHooks {
    fn plan(&self, _ctx: &Context) -> Option<Map<String, Json>> {
        None
    }
    fn project<'a>(&'a self, _phase: ProjectPhase<'a>) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async { Err(Error::with_message(ErrorType::GeneralAccessForbidden, "Project is blocked.")) })
    }
}

#[utopia_async::test]
async fn init_hook_errors_render_as_s3_xml_not_json() {
    let env = setup("init_hook_xml", Arc::new(BlockingHooks)).await;
    let res = send(&env.platform, sign_and_build("GET", "/v1/s3", "", b"", None, &[])).await;
    assert_eq!(res.status, 403);
    assert_eq!(res.header("content-type"), "application/xml");
    let body = res.text();
    assert!(body.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"), "{body}");
    assert!(body.contains("<Code>AccessDenied</Code>"), "{body}");
    assert!(body.contains("<Message>Project is blocked.</Message>"), "{body}");
}

#[utopia_async::test]
async fn overwrite_with_content_encoding_gzip_preserves_header() {
    let env = setup("overwrite_gzip", Arc::new(DefaultHooks)).await;
    let create = send(&env.platform, sign_and_build("PUT", "/v1/s3/enc", "", b"", None, &[])).await;
    assert_eq!(create.status, 200);

    // 1. 0 bytes -> GET with Accept-Encoding: gzip
    let p0 = send(
        &env.platform,
        sign_and_build("PUT", "/v1/s3/enc/object.txt", "", b"", None, &[("content-type", "text/plain")]),
    )
    .await;
    assert_eq!(p0.status, 200);
    let g0 = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/enc/object.txt", "", b"", None, &[("accept-encoding", "gzip")]),
    )
    .await;
    assert_eq!(g0.status, 200);
    assert_eq!(g0.header("content-encoding"), "");

    // 2. 4096 bytes -> GET with Accept-Encoding: gzip
    let b4096 = vec![b'a'; 4096];
    let p1 = send(
        &env.platform,
        sign_and_build("PUT", "/v1/s3/enc/object.txt", "", &b4096, None, &[("content-type", "text/plain")]),
    )
    .await;
    assert_eq!(p1.status, 200);
    let g1 = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/enc/object.txt", "", b"", None, &[("accept-encoding", "gzip")]),
    )
    .await;
    assert_eq!(g1.status, 200);
    assert_eq!(g1.header("content-encoding"), "");

    // 3. Multipart upload overwriting object.txt -> GET
    let init = send(&env.platform, sign_and_build("POST", "/v1/s3/enc/object.txt", "uploads=", b"", None, &[])).await;
    assert_eq!(init.status, 200);
    let init_text = init.text();
    let upload_id = init_text.split("<UploadId>").nth(1).unwrap().split("</UploadId>").next().unwrap();
    let part = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/enc/object.txt",
            &format!("partNumber=1&uploadId={upload_id}"),
            b"mp-body",
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(part.status, 200);
    let etag1 = part.header("etag");
    let complete_xml = format!(
        "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>{etag1}</ETag></Part></CompleteMultipartUpload>"
    );
    let complete = send(
        &env.platform,
        sign_and_build(
            "POST",
            "/v1/s3/enc/object.txt",
            &format!("uploadId={upload_id}"),
            complete_xml.as_bytes(),
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(complete.status, 200);
    let gm = send(
        &env.platform,
        sign_and_build("GET", "/v1/s3/enc/object.txt", "", b"", None, &[("accept-encoding", "gzip")]),
    )
    .await;
    assert_eq!(gm.status, 200);
    assert_eq!(gm.body, b"mp-body");
    assert_eq!(gm.header("content-encoding"), "");

    // 4. Overwrite with Content-Encoding: gzip -> GET
    let gzip_bytes = b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03abc";
    let p2 = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/enc/object.txt",
            "",
            gzip_bytes,
            None,
            &[("content-type", "text/plain"), ("content-encoding", "gzip")],
        ),
    )
    .await;
    assert_eq!(p2.status, 200);

    let get = send(&env.platform, sign_and_build("GET", "/v1/s3/enc/object.txt", "", b"", None, &[])).await;
    assert_eq!(get.status, 200);
    assert_eq!(get.header("content-encoding"), "gzip", "headers={:?}", get.headers);
    assert_eq!(get.body, gzip_bytes);
}

#[utopia_async::test]
async fn partial_batch_delete_still_delivers_events_and_audits_for_deleted_keys() {
    let env = setup("partial_batch_delete", Arc::new(DefaultHooks)).await;
    let put = send(&env.platform, sign_and_build("PUT", "/v1/s3/public-s3/first.txt", "", b"hello", None, &[])).await;
    assert_eq!(put.status, 200);

    // Wait for create's shutdown messages, then clear recording log so we observe only the batch delete.
    utopia_async::sleep(Duration::from_millis(80)).await;
    env.args.lock().unwrap().clear();

    // First key is valid and deleted; second key is a folder marker and triggers 400 InvalidRequest.
    let batch_xml = b"<Delete><Object><Key>first.txt</Key></Object><Object><Key>not-a-file/</Key></Object></Delete>";
    let res = send(&env.platform, sign_and_build("POST", "/v1/s3/public-s3", "delete=", batch_xml, None, &[])).await;
    assert_eq!(res.status, 400, "expected 400 for folder key: {}", res.text());
    assert!(res.text().contains("<Code>InvalidRequest</Code>"), "{}", res.text());

    // First key was genuinely deleted before the second key failed.
    let gone = send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/first.txt", "", b"", None, &[])).await;
    assert_eq!(gone.status, 404);

    // Even though the batch response was 400, committed side effects for `first.txt` must still publish.
    utopia_async::sleep(Duration::from_millis(80)).await;

    let audits = messages(&env.args, "LPUSH", "utopia-queue.queue.v1-audits");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "file.delete"), "missing file.delete audit: {audits:?}");

    let deletes = messages(&env.args, "LPUSH", "utopia-queue.queue.v1-deletes");
    assert!(
        deletes.iter().any(|m| m["payload"]["type"] == "cacheByResource"),
        "missing cacheByResource delete: {deletes:?}"
    );

    let realtime = messages(&env.args, "PUBLISH", "realtime");
    assert!(
        realtime.iter().any(|m| m["data"]["events"]
            .as_array()
            .is_some_and(|e| e.iter().any(|v| v.as_str().unwrap_or("").ends_with(".delete")))),
        "missing realtime delete event for committed key: {realtime:?}"
    );
}

struct PermissiveOriginHooks;
impl Hooks for PermissiveOriginHooks {
    fn permissive_origin(&self, route: &appwrite_core::platform::Route) -> bool {
        route.labels().any_origin
    }
}

#[utopia_async::test]
async fn permissive_origin_hook_echoes_any_origin_without_credentials() {
    let env = setup("permissive_origin", Arc::new(PermissiveOriginHooks)).await;
    let origin = "https://presigned.example.test";

    let (parts, ()) = http::Request::builder()
        .method("OPTIONS")
        .uri("/v1/s3/public-s3/cors.txt")
        .header("host", "cloud.appwrite.test")
        .header("origin", origin)
        .header("access-control-request-method", "PUT")
        .body(())
        .unwrap()
        .into_parts();
    let preflight = send(&env.platform, utopia_http::Request::from_http(&parts, Bytes::new(), None)).await;
    assert_eq!(preflight.status, 204);
    assert_eq!(preflight.header("access-control-allow-origin"), origin);
    assert_eq!(preflight.header("access-control-allow-credentials"), "false");
    assert!(preflight.header("access-control-allow-methods").contains("PUT"));

    let put = send(
        &env.platform,
        sign_and_build("PUT", "/v1/s3/public-s3/cors.txt", "", b"hello", None, &[("origin", origin)]),
    )
    .await;
    assert_eq!(put.status, 200);
    assert_eq!(put.header("access-control-allow-origin"), origin);
    assert_eq!(put.header("access-control-allow-credentials"), "false");
    assert!(put.header("access-control-expose-headers").contains("ETag"));

    let get =
        send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/cors.txt", "", b"", None, &[("origin", origin)]))
            .await;
    assert_eq!(get.status, 200);
    assert_eq!(get.header("access-control-allow-origin"), origin);
    assert_eq!(get.header("access-control-allow-credentials"), "false");
}

#[utopia_async::test]
async fn put_object_preserves_single_byte_zero_payload() {
    let env = setup("zero_byte", Arc::new(DefaultHooks)).await;

    // 1. Header-signed SigV4 with body `b"0"`.
    let put = send(&env.platform, sign_and_build("PUT", "/v1/s3/public-s3/zero-signed.txt", "", b"0", None, &[])).await;
    assert_eq!(put.status, 200, "signed PUT b\"0\" failed: {}", put.text());
    assert_eq!(put.header("etag"), "\"cfcd208495d565ef66e7dff9f98764da\"");

    let get = send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/zero-signed.txt", "", b"", None, &[])).await;
    assert_eq!(get.status, 200);
    assert_eq!(get.body, b"0");
    assert_eq!(get.header("content-length"), "1");

    // 2. UNSIGNED-PAYLOAD with body `b"0"`.
    let put_u = send(
        &env.platform,
        sign_and_build("PUT", "/v1/s3/public-s3/zero-unsigned.txt", "", b"0", Some("UNSIGNED-PAYLOAD"), &[]),
    )
    .await;
    assert_eq!(put_u.status, 200, "unsigned PUT b\"0\" failed: {}", put_u.text());
    let get_u =
        send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/zero-unsigned.txt", "", b"", None, &[])).await;
    assert_eq!(get_u.status, 200);
    assert_eq!(get_u.body, b"0");
}

#[utopia_async::test]
async fn php_initiated_multipart_with_empty_array_parts_completes_on_rust() {
    let env = setup("php_multipart_handoff", Arc::new(DefaultHooks)).await;

    // Seed a multipart state record exactly as PHP `json_encode(['parts' => []])` writes it:
    // `"parts": []` (JSON array instead of JSON object).
    let upload_id = "php-handoff-upload-1";
    let key = format!("s3.multipart.state.{PROJECT_ID}.{upload_id}");
    let php_state = serde_json::json!({
        "uploadId": upload_id,
        "bucketId": "public-s3",
        "key": "from-php.txt",
        "fileId": "php-file-1",
        "folder": "",
        "name": "from-php.txt",
        "path": "/tmp/appwrite-s3-test-php_multipart_handoff/app-p1/public-s3/php-file-1.txt",
        "contentType": "text/plain",
        "metadata": {},
        "initiated": "2026-12-22T00:00:00.000Z",
        "parts": [],
    });
    let encoded = serde_json::to_string(&php_state).unwrap();
    env.platform.state().cache.save(&key, &php_std::Value::from(encoded.as_str()), "", 0).await.unwrap();

    // Uploading part 1 on Rust must coerce `"parts": []` -> `{}` rather than panicking.
    let part = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/public-s3/from-php.txt",
            &format!("partNumber=1&uploadId={upload_id}"),
            b"hello-from-php-handoff",
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(part.status, 200, "UploadPart failed: {}", part.text());
    let etag = part.header("etag");
    assert!(!etag.is_empty());

    let complete_xml = format!(
        "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>{etag}</ETag></Part></CompleteMultipartUpload>"
    );
    let complete = send(
        &env.platform,
        sign_and_build(
            "POST",
            "/v1/s3/public-s3/from-php.txt",
            &format!("uploadId={upload_id}"),
            complete_xml.as_bytes(),
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(complete.status, 200, "CompleteMultipartUpload failed: {}", complete.text());

    let get = send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/from-php.txt", "", b"", None, &[])).await;
    assert_eq!(get.status, 200);
    assert_eq!(get.body, b"hello-from-php-handoff");
}

#[utopia_async::test]
async fn cancelled_with_lock_releases_redis_lock_for_next_caller() {
    let env = setup("lock_cancel", Arc::new(DefaultHooks)).await;
    let state = env.platform.state();

    // Start an operation holding the lock, then cancel (drop) its future mid-flight.
    let state_a = state.clone();
    let handle = utopia_async::spawn(async move {
        appwrite_s3::base::with_lock(&state_a, "s3:cancel-test-key", 600, 1.0, || async {
            utopia_async::sleep(Duration::from_secs(30)).await;
            Ok::<(), appwrite_s3::base::S3Error>(())
        })
        .await
    });

    // Give the task time to acquire the lock in Redis, then abort it.
    utopia_async::sleep(Duration::from_millis(80)).await;
    handle.abort();
    let _ = handle.await;

    // Wait briefly for the Drop guard's spawned release task to run EVAL del.
    utopia_async::sleep(Duration::from_millis(80)).await;

    // A second caller must be able to acquire the same lock immediately (not stall for 600s).
    let acquired = utopia_async::timeout(
        Duration::from_secs(2),
        appwrite_s3::base::with_lock(state, "s3:cancel-test-key", 600, 1.0, || async {
            Ok::<usize, appwrite_s3::base::S3Error>(42)
        }),
    )
    .await
    .expect("lock should be released on cancellation, not held for 600s")
    .expect("lock body should succeed");
    assert_eq!(acquired, 42);
}

#[utopia_async::test]
async fn copy_object_supports_self_copy_and_falls_back_to_sniffing_when_restricted() {
    let env = setup("copy_perf_and_sniff", Arc::new(DefaultHooks)).await;

    // 1. Upload plain text object into public-s3.
    let put = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/public-s3/src.txt",
            "",
            b"hello server-side copy",
            None,
            &[("content-type", "text/plain"), ("x-amz-meta-v", "1")],
        ),
    )
    .await;
    assert_eq!(put.status, 200);
    let orig_etag = put.header("etag");

    // 2. Self-copy with metadata REPLACE must keep bytes intact and update metadata.
    let self_copy = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/public-s3/src.txt",
            "",
            b"",
            None,
            &[
                ("x-amz-copy-source", "/public-s3/src.txt"),
                ("x-amz-metadata-directive", "REPLACE"),
                ("x-amz-meta-v", "2"),
            ],
        ),
    )
    .await;
    assert_eq!(self_copy.status, 200, "self copy failed: {}", self_copy.text());
    let get = send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/src.txt", "", b"", None, &[])).await;
    assert_eq!(get.status, 200);
    assert_eq!(get.body, b"hello server-side copy");
    assert_eq!(get.header("etag"), orig_etag);
    assert_eq!(get.header("x-amz-meta-v"), "2");

    // 3. Create a destination bucket restricted to `png`, then copy the text object as `fake.png`.
    // Must fall back to magic-byte sniffing and reject the disguised text payload.
    let mut proj = appwrite_core::database::Project::empty();
    proj.id = PROJECT_ID.into();
    proj.sequence = "1".into();
    proj.database = "database_db_main".into();
    let db = env.platform.state().databases.project(&proj, Databases::unchecked()).unwrap();
    let mut restricted = Document::empty();
    restricted.put("$id", Value::from("png-only"));
    restricted.put("$permissions", list(std::iter::empty()));
    restricted.put("name", Value::from("png-only"));
    restricted.put("enabled", Value::Bool(true));
    restricted.put("maximumFileSize", Value::Int(10_000_000));
    restricted.put("allowedFileExtensions", list([Value::from("png")]));
    restricted.put("fileSecurity", Value::Bool(false));
    restricted.put("compression", Value::from("none"));
    restricted.put("encryption", Value::Bool(false));
    restricted.put("antivirus", Value::Bool(false));
    restricted.put("transformations", Value::Bool(true));
    restricted.put("stripMetadata", Value::Bool(false));
    restricted.put("search", Value::from("png-only"));
    let created = db.authorization().skip(db.create_document("buckets", restricted)).await.unwrap();
    let bucket_seq = created.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let files_col = appwrite_storage::files_collection(&format!("bucket_{bucket_seq}"), Vec::new(), false).unwrap();
    db.authorization().skip(db.create_collection(files_col)).await.unwrap();

    let disguised = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/png-only/fake.png",
            "",
            b"",
            None,
            &[("x-amz-copy-source", "/public-s3/src.txt")],
        ),
    )
    .await;
    assert_eq!(disguised.status, 400, "expected sniffing rejection, got {}: {}", disguised.status, disguised.text());
}

#[utopia_async::test]
async fn large_put_and_multipart_part_use_blocking_hash_path_cleanly() {
    let env = setup("large_blocking_hash", Arc::new(DefaultHooks)).await;
    // 300 KiB exceeds BLOCKING_HASH_THRESHOLD (256 KiB) to exercise spawn_blocking hashing.
    let payload: Vec<u8> = (0..(300 * 1024)).map(|i| (i % 251) as u8).collect();
    let expected_md5 = format!("\"{}\"", appwrite_storage::md5_hex(&payload));

    let put = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/public-s3/large.bin",
            "",
            &payload,
            None,
            &[("content-type", "application/octet-stream")],
        ),
    )
    .await;
    assert_eq!(put.status, 200, "large PutObject failed: {}", put.text());
    assert_eq!(put.header("etag"), expected_md5);

    let get = send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/large.bin", "", b"", None, &[])).await;
    assert_eq!(get.status, 200);
    assert_eq!(get.body, payload);

    // Multipart upload with a 300 KiB part signed via UNSIGNED-PAYLOAD exercises hash_part_digests on blocking pool.
    let init =
        send(&env.platform, sign_and_build("POST", "/v1/s3/public-s3/large-mp.bin", "uploads=", b"", None, &[])).await;
    assert_eq!(init.status, 200);
    let init_xml = init.text();
    let start = init_xml.find("<UploadId>").unwrap() + "<UploadId>".len();
    let end = init_xml[start..].find("</UploadId>").unwrap() + start;
    let upload_id = &init_xml[start..end];

    let part = send(
        &env.platform,
        sign_and_build(
            "PUT",
            "/v1/s3/public-s3/large-mp.bin",
            &format!("partNumber=1&uploadId={upload_id}"),
            &payload,
            Some("UNSIGNED-PAYLOAD"),
            &[],
        ),
    )
    .await;
    assert_eq!(part.status, 200, "large UploadPart failed: {}", part.text());
    assert_eq!(part.header("etag"), expected_md5);

    let complete_xml = format!(
        "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>{expected_md5}</ETag></Part></CompleteMultipartUpload>"
    );
    let complete = send(
        &env.platform,
        sign_and_build(
            "POST",
            "/v1/s3/public-s3/large-mp.bin",
            &format!("uploadId={upload_id}"),
            complete_xml.as_bytes(),
            None,
            &[],
        ),
    )
    .await;
    assert_eq!(complete.status, 200, "large CompleteMultipartUpload failed: {}", complete.text());
    let get_mp = send(&env.platform, sign_and_build("GET", "/v1/s3/public-s3/large-mp.bin", "", b"", None, &[])).await;
    assert_eq!(get_mp.status, 200);
    assert_eq!(get_mp.body, payload);
}
