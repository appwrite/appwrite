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
use utopia_storage::{Device, DeviceType, Local, S3};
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
        }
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
    let settings = Settings { device: String::new(), connection: connection.clone(), ..settings.clone() };
    Some(settings.device(&format!("{CACHE}/app-{project_id}"), cache_client().clone()))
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
}
