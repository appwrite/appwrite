//! The device a project's files are stored on: the `deviceForFiles`
//! resource (`app/init/resources/request.php`), `getDevice(APP_STORAGE_UPLOADS
//! . '/app-' . $project->getId())` of `app/init/resources.php`.
//!
//! The settings are PHP's `_APP_STORAGE_*` and `_APP_CONNECTIONS_STORAGE`,
//! read once. Every S3-compatible device shares one HTTP client, so its
//! connections are kept alive across requests; PHP builds a client per
//! device.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use utopia_storage::s3::{Client, HttpClient, Retry, RetryStrategy};
use utopia_storage::{Device, DeviceType, Fallback, Local, S3};
use utopia_system::env;

/// `APP_STORAGE_UPLOADS`.
pub const UPLOADS: &str = "/storage/uploads";
/// `APP_STORAGE_VIDEOS`.
pub const VIDEOS: &str = "/storage/videos";
/// `APP_STORAGE_ERRORS`: the source maps and other artifacts of Errors releases.
pub const ERRORS: &str = "/storage/errors";

/// The credentials of one provider (`_APP_STORAGE_<PROVIDER>_*`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Credentials {
    pub access_key: String,
    pub secret: String,
    pub region: String,
    pub bucket: String,
}

impl Credentials {
    fn from_env(prefix: &str) -> Self {
        let get = |name: &str| env(&format!("_APP_STORAGE_{prefix}{name}")).unwrap_or_default();
        Credentials {
            access_key: get("ACCESS_KEY"),
            secret: get("SECRET"),
            region: get("REGION"),
            bucket: get("BUCKET"),
        }
    }
}

/// What `getDevice()` reads from the environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// `_APP_STORAGE_DEVICE`, lowercased.
    pub device: String,
    /// `_APP_STORAGE_S3_*`.
    pub s3: Credentials,
    /// `_APP_STORAGE_S3_ENDPOINT`.
    pub s3_endpoint: String,
    /// `_APP_STORAGE_S3_PATH_STYLE`.
    pub s3_path_style: String,
    /// `_APP_CONNECTIONS_STORAGE`.
    pub connection: String,
    pub do_spaces: Credentials,
    pub backblaze: Credentials,
    pub linode: Credentials,
    pub wasabi: Credentials,
    /// `_APP_CONNECTIONS_STORAGE_CODE`: the connection of function and site code, sources and
    /// builds alike, when it has one of its own.
    pub code: String,
    /// `_APP_CONNECTIONS_STORAGE_CODE_FALLBACK`: where code is also looked up while it moves to
    /// another bucket.
    pub code_fallback: String,
}

/// `DeviceType::tryFrom($value) ?? DeviceType::Local`.
fn device_type(value: &str) -> DeviceType {
    [
        DeviceType::Local,
        DeviceType::S3,
        DeviceType::AwsS3,
        DeviceType::DoSpaces,
        DeviceType::Backblaze,
        DeviceType::Linode,
        DeviceType::Wasabi,
    ]
    .into_iter()
    .find(|kind| kind.as_str() == value)
    .unwrap_or(DeviceType::Local)
}

impl Settings {
    pub fn from_env() -> Self {
        Settings {
            device: env("_APP_STORAGE_DEVICE").unwrap_or_default().to_lowercase(),
            s3: Credentials::from_env("S3_"),
            s3_endpoint: env("_APP_STORAGE_S3_ENDPOINT").unwrap_or_default(),
            s3_path_style: env("_APP_STORAGE_S3_PATH_STYLE").unwrap_or_default(),
            connection: env("_APP_CONNECTIONS_STORAGE").unwrap_or_default(),
            do_spaces: Credentials::from_env("DO_SPACES_"),
            backblaze: Credentials::from_env("BACKBLAZE_"),
            linode: Credentials::from_env("LINODE_"),
            wasabi: Credentials::from_env("WASABI_"),
            code: env("_APP_CONNECTIONS_STORAGE_CODE").unwrap_or_default(),
            code_fallback: env("_APP_CONNECTIONS_STORAGE_CODE_FALLBACK").unwrap_or_default(),
        }
    }

    /// These settings with `connection` alone, whatever `_APP_STORAGE_DEVICE` says.
    pub fn connected(&self, connection: &str) -> Self {
        Settings { device: String::new(), connection: connection.to_owned(), ..self.clone() }
    }

    /// The settings `getDevice()` uses for the functions, sites and builds folders.
    ///
    /// The devices they make only write: the fallback is where PHP also looks code up, so it is
    /// checked as `getDevice()` checks it, but not opened. [`Self::code_device`] opens it.
    pub fn code(&self) -> Result<Self, String> {
        let code = if self.code.is_empty() { self.clone() } else { self.connected(&self.code) };
        let is_local = |settings: &Self| settings.resolve().0 == DeviceType::Local;
        if !self.code_fallback.is_empty() && (is_local(&code) || is_local(&self.connected(&self.code_fallback))) {
            return Err("_APP_CONNECTIONS_STORAGE_CODE_FALLBACK cannot be used with local storage".to_owned());
        }
        Ok(code)
    }

    /// `getDevice($root)` for a root under one of the code folders, which also looks files up on
    /// the fallback.
    pub fn code_device(&self, root: &str, client: Arc<dyn Client>) -> utopia_storage::Result<Arc<dyn Device>> {
        let device = self.code().map_err(utopia_storage::Error::Storage)?.device(root, client.clone())?;
        if self.code_fallback.is_empty() {
            return Ok(device);
        }
        let fallback = self.connected(&self.code_fallback).device(root, client)?;
        Ok(Arc::new(Fallback::new(device, fallback)?))
    }

    /// The `s3://bucket/key` URL of a path of [`device`](Self::device)
    /// (`Deployments::objectUrl()`). A path on an endpoint already starts with the bucket.
    pub fn object_url(&self, path: &str) -> String {
        let (kind, credentials) = self.resolve();
        let bucket = match kind {
            DeviceType::Local => "",
            DeviceType::S3 | DeviceType::AwsS3 if !self.s3_endpoint.is_empty() => "",
            _ => credentials.bucket.trim_matches('/'),
        };
        let path = path.trim_start_matches('/');
        if bucket.is_empty() { format!("s3://{path}") } else { format!("s3://{bucket}/{path}") }
    }

    /// The device type and credentials `getDevice()` picks: an explicit
    /// connection, unless the generic S3 settings are complete and the
    /// device is S3; otherwise the configured device with the S3 credentials
    /// when they are complete, else its provider's own.
    pub fn resolve(&self) -> (DeviceType, Credentials) {
        let configured = device_type(&self.device);
        let s3 = &self.s3;
        let has_s3 = !s3.access_key.is_empty() && !s3.secret.is_empty() && !s3.bucket.is_empty();
        let is_s3 = matches!(configured, DeviceType::S3 | DeviceType::AwsS3);
        if !self.connection.is_empty() && (!is_s3 || !has_s3) {
            return match utopia_dsn::Dsn::parse(&self.connection) {
                Ok(dsn) => {
                    let text = |bytes: Option<&[u8]>| bytes.map(|b| String::from_utf8_lossy(b).into_owned());
                    let region = dsn.param("region").ok().flatten();
                    (
                        device_type(dsn.scheme()),
                        Credentials {
                            access_key: text(dsn.user()).unwrap_or_default(),
                            secret: text(dsn.password()).unwrap_or_default(),
                            region: text(region).unwrap_or_default(),
                            bucket: String::from_utf8_lossy(dsn.path()).trim_start_matches('/').to_owned(),
                        },
                    )
                }
                // `Console::warning(...)`: an invalid DSN is the local device.
                Err(_) => (DeviceType::Local, Credentials::default()),
            };
        }
        let own = match configured {
            DeviceType::Local => return (DeviceType::Local, Credentials::default()),
            DeviceType::S3 | DeviceType::AwsS3 => s3,
            DeviceType::DoSpaces => &self.do_spaces,
            DeviceType::Backblaze => &self.backblaze,
            DeviceType::Linode => &self.linode,
            DeviceType::Wasabi => &self.wasabi,
        };
        (configured, if has_s3 { s3.clone() } else { own.clone() })
    }

    /// `getDevice($root)`, its S3 requests sent through `client`.
    pub fn device(&self, root: &str, client: Arc<dyn Client>) -> utopia_storage::Result<Arc<dyn Device>> {
        let (kind, c) = self.resolve();
        let s3 = match kind {
            DeviceType::Local => return Ok(Arc::new(Local::new(root))),
            DeviceType::S3 | DeviceType::AwsS3 if !self.s3_endpoint.is_empty() => {
                let bucket_root = if c.bucket.is_empty() {
                    root.trim_start_matches('/').to_owned()
                } else {
                    format!("{}/{}", c.bucket, root.trim_start_matches('/'))
                };
                let name = c.bucket.trim_matches('/').split('/').next().unwrap_or_default().to_owned();
                let mut s3 = S3::new(bucket_root, c.access_key, c.secret, &self.s3_endpoint, c.region)?;
                if !name.is_empty() {
                    s3 = s3.with_bucket(name)?;
                }
                let path_style = match self.s3_path_style.as_str() {
                    "enabled" => Some(true),
                    "disabled" => Some(false),
                    _ => None,
                };
                s3.with_path_style(path_style)?
            }
            DeviceType::S3 | DeviceType::AwsS3 => S3::aws(root, c.access_key, c.secret, c.bucket, c.region)?,
            DeviceType::DoSpaces => S3::do_spaces(root, c.access_key, c.secret, c.bucket, c.region)?,
            DeviceType::Backblaze => S3::backblaze(root, c.access_key, c.secret, c.bucket, c.region)?,
            DeviceType::Linode => S3::linode(root, c.access_key, c.secret, c.bucket, c.region)?,
            DeviceType::Wasabi => S3::wasabi(root, c.access_key, c.secret, c.bucket, c.region)?,
        };
        Ok(Arc::new(s3.with_client(client)))
    }
}

/// The settings and the shared S3 client, made on first use.
fn shared() -> &'static (Settings, Arc<dyn Client>) {
    static SHARED: OnceLock<(Settings, Arc<dyn Client>)> = OnceLock::new();
    SHARED.get_or_init(|| {
        let client: Arc<dyn Client> = Arc::new(Retry::new(HttpClient::new(), RetryStrategy::default()));
        (Settings::from_env(), client)
    })
}

/// `deviceForFiles` of project `project_id`.
pub fn files(project_id: &str) -> utopia_storage::Result<Arc<dyn Device>> {
    let (settings, client) = shared();
    let base = env("_APP_RUST_STORAGE_UPLOADS").filter(|root| !root.is_empty());
    let base = base.as_deref().unwrap_or(UPLOADS);
    settings.device(&format!("{base}/app-{project_id}"), client.clone())
}

/// A folder of function and site code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// `APP_STORAGE_SITES`: the sources of sites' deployments.
    Sites,
    /// `APP_STORAGE_BUILDS`: the output of every build, and the build caches.
    Builds,
}

/// Whether this service has an explicit code connection or a local code root.
/// The default uploads device alone does not mean the service mounts builds.
pub fn code_configured() -> bool {
    !shared().0.code.is_empty() || env("_APP_RUST_STORAGE_CODE").is_some_and(|root| !root.is_empty())
}

/// `deviceForSites` or `deviceForBuilds` of project `project_id`. `_APP_RUST_STORAGE_CODE` moves the
/// folders out of `/storage`.
pub fn code(folder: Code, project_id: &str) -> utopia_storage::Result<Arc<dyn Device>> {
    let (settings, client) = shared();
    let base = env("_APP_RUST_STORAGE_CODE").filter(|root| !root.is_empty());
    let base = base.as_deref().unwrap_or("/storage");
    let folder = match folder {
        Code::Sites => "sites",
        Code::Builds => "builds",
    };
    settings.code_device(&format!("{base}/{folder}/app-{project_id}"), client.clone())
}

/// `deviceForVideos` of project `project_id`: its renditions, captions and timelines.
pub fn videos(project_id: &str) -> utopia_storage::Result<Arc<dyn Device>> {
    let (settings, client) = shared();
    let base = env("_APP_RUST_STORAGE_VIDEOS").filter(|root| !root.is_empty());
    let base = base.as_deref().unwrap_or(VIDEOS);
    settings.device(&format!("{base}/app-{project_id}"), client.clone())
}

/// The device of project `project_id`'s Errors artifacts: `_APP_CONNECTIONS_STORAGE_ERRORS` when
/// set, else the device every other file is on.
pub fn errors(project_id: &str) -> utopia_storage::Result<Arc<dyn Device>> {
    let (settings, client) = shared();
    let base = env("_APP_RUST_STORAGE_ERRORS").filter(|root| !root.is_empty());
    let root = format!("{}/app-{project_id}", base.as_deref().unwrap_or(ERRORS));
    match env("_APP_CONNECTIONS_STORAGE_ERRORS").filter(|connection| !connection.is_empty()) {
        Some(connection) => {
            Settings { device: String::new(), connection, ..settings.clone() }.device(&root, client.clone())
        }
        None => settings.device(&root, client.clone()),
    }
}

/// `APP_STORAGE_CACHE`: the response cache's root, on its device as on the filesystem.
pub const CACHE: &str = "/storage/cache";

/// Short-timeout S3 client for the response cache (`cacheClient` in `app/init/resources.php`),
/// so a paused or unreachable cache device turns into a fast miss and falls back to the filesystem.
fn cache_client() -> &'static Arc<dyn Client> {
    static CLIENT: OnceLock<Arc<dyn Client>> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Arc::new(Retry::new(HttpClient::new().with_timeout(Duration::from_secs(1)), RetryStrategy::new(1, 0.05, 0.05)))
    })
}

/// The device of the response cache's entries of project `project_id`, `getDevice(APP_STORAGE_CACHE
/// . '/app-' . $project->getId(), $connection)` with `_APP_CONNECTIONS_STORAGE_CACHE`: `None`
/// when that is unset, so the entries stay on the filesystem. The connection is authoritative,
/// whatever `_APP_STORAGE_DEVICE` says.
pub fn cache(project_id: &str) -> Option<utopia_storage::Result<Arc<dyn Device>>> {
    static CONNECTION: OnceLock<String> = OnceLock::new();
    let connection = CONNECTION.get_or_init(|| env("_APP_CONNECTIONS_STORAGE_CACHE").unwrap_or_default());
    if connection.is_empty() {
        return None;
    }
    let (settings, _) = shared();
    Some(settings.connected(connection).device(&format!("{CACHE}/app-{project_id}"), cache_client().clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> Arc<dyn Client> {
        Arc::new(HttpClient::new())
    }

    fn credentials(prefix: &str) -> Credentials {
        Credentials {
            access_key: format!("{prefix}-key"),
            secret: format!("{prefix}-secret"),
            region: format!("{prefix}-region"),
            bucket: format!("{prefix}-bucket"),
        }
    }

    #[test]
    fn nothing_set_is_the_local_device() {
        let device = Settings::default().device("/storage/uploads/app-p1", client()).unwrap();
        assert_eq!(device.kind(), DeviceType::Local);
        assert_eq!(device.root(), "/storage/uploads/app-p1");
    }

    /// `getDevice()`: the connection is used unless the device is S3 with
    /// complete S3 settings.
    #[test]
    fn a_connection_is_used_unless_s3_is_configured() {
        let connection = "dospaces://key:secret@digitalocean/cloud-fra1-prod-storage?region=fra1".to_owned();
        let settings = Settings { connection: connection.clone(), ..Settings::default() };
        let (kind, c) = settings.resolve();
        assert_eq!(kind, DeviceType::DoSpaces);
        assert_eq!(
            c,
            Credentials {
                access_key: "key".into(),
                secret: "secret".into(),
                region: "fra1".into(),
                bucket: "cloud-fra1-prod-storage".into()
            }
        );
        let device = settings.device("/storage/uploads/app-p1", client()).unwrap();
        assert_eq!((device.kind(), device.root()), (DeviceType::DoSpaces, "/storage/uploads/app-p1"));

        let s3 = Settings {
            device: "s3".into(),
            s3: credentials("s3"),
            s3_endpoint: "http://minio:9000".into(),
            connection,
            ..Settings::default()
        };
        let device = s3.device("/storage/uploads/app-p1", client()).unwrap();
        assert_eq!((device.kind(), device.root()), (DeviceType::S3, "s3-bucket/storage/uploads/app-p1"));

        // An unknown scheme, and an invalid DSN, are the local device.
        let unknown = Settings { connection: "ftp://a:b@host/bucket".into(), ..Settings::default() };
        assert_eq!(unknown.resolve().0, DeviceType::Local);
    }

    /// A provider takes the S3 credentials when they are complete, else its own.
    #[test]
    fn a_provider_prefers_complete_s3_credentials() {
        let settings = Settings { device: "wasabi".into(), wasabi: credentials("wasabi"), ..Settings::default() };
        assert_eq!(settings.resolve(), (DeviceType::Wasabi, credentials("wasabi")));
        let both = Settings { s3: credentials("s3"), ..settings.clone() };
        assert_eq!(both.resolve(), (DeviceType::Wasabi, credentials("s3")));
        let partial = Settings { s3: Credentials { bucket: String::new(), ..credentials("s3") }, ..settings };
        assert_eq!(partial.resolve(), (DeviceType::Wasabi, credentials("wasabi")));
        let unknown = Settings { device: "ftp".into(), s3: credentials("s3"), ..Settings::default() };
        assert_eq!(unknown.resolve().0, DeviceType::Local);
    }

    /// Without an endpoint, S3 is Amazon's: `new AWS($root, ...)`.
    #[test]
    fn s3_without_an_endpoint_is_aws() {
        let settings = Settings { device: "s3".into(), s3: credentials("s3"), ..Settings::default() };
        let device = settings.device("/storage/uploads/app-p1", client()).unwrap();
        assert_eq!((device.kind(), device.root()), (DeviceType::AwsS3, "/storage/uploads/app-p1"));
    }

    const FILES: &str = "dospaces://key:secret@host/files?region=fra1";
    const CODE: &str = "s3://key:secret@host/code?region=eu-central-1";

    fn code_url(settings: &Settings) -> Result<String, String> {
        let code = settings.code()?;
        let device = code.device("/storage/builds/app-p", client()).map_err(|error| error.to_string())?;
        Ok(code.object_url(&device.path("d/code.erofs")))
    }

    #[test]
    fn code_is_kept_in_the_bucket_of_its_own_connection() {
        let url = |bucket: &str| Ok(format!("s3://{bucket}/storage/builds/app-p/d/code.erofs"));
        let files = Settings { connection: FILES.into(), ..Settings::default() };
        assert_eq!(code_url(&files), url("files"));
        let own = Settings { code: CODE.into(), ..files.clone() };
        assert_eq!(code_url(&own), url("code"));

        let s3 = Settings { device: "s3".into(), s3: credentials("s3"), ..files };
        assert_eq!(code_url(&s3), url("s3-bucket"));
        // The connection of code wins over a complete S3 configuration, and keeps its endpoint
        let own = Settings { code: CODE.into(), s3_endpoint: "http://minio:9000".into(), ..s3 };
        assert_eq!(code_url(&own), url("code"));
    }

    #[test]
    fn a_fallback_for_code_needs_two_remote_devices() {
        let moving = Settings { code: CODE.into(), code_fallback: FILES.into(), ..Settings::default() };
        assert_eq!(code_url(&moving).unwrap(), "s3://code/storage/builds/app-p/d/code.erofs");
        let device = moving.code_device("/storage/builds/app-p", client()).unwrap();
        assert!(device.as_any().is::<Fallback>());
        assert!(Settings { code_fallback: "local://localhost".into(), ..moving.clone() }.code().is_err());
        assert!(Settings { code: String::new(), ..moving }.code().is_err());
    }
}
