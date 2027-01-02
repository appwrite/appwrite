//! Licensing: handing a device the key of an encrypted package.
//!
//! A device that meets an encrypted segment asks its DRM system for the key, and
//! the system writes a request only a licence service can read. A [`Drm`] takes that
//! request and answers with the licence, by asking the vendor it stands for:
//!
//! ```no_run
//! use utopia_video::drm::{Axinom, AxinomConfig, Drm};
//! use utopia_video::{Key, Protection, Scheme, System};
//!
//! # async fn example(request: &[u8]) -> utopia_video::Result<()> {
//! let axinom = Axinom::new(AxinomConfig {
//!     key_id: "aa0151d7-081c-4699-a049-fc584556c9d2".into(),
//!     key: "RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=".into(),
//!     widevine: Some("https://tenant.drm-widevine-licensing.axprod.net/AcquireLicense".into()),
//!     ..AxinomConfig::default()
//! })?;
//! let key = Key::new("0123456789abcdef0123456789abcdef", "00112233445566778899aabbccddeeff", None)?;
//! let licence = axinom.license(System::Widevine, request, &Protection::new(Scheme::Cenc, key)?, None).await?;
//! # Ok(())
//! # }
//! ```
//!
//! The request and the licence pass through untouched: neither can be read here. The
//! key is the caller's, so the vendor is told which key to put in the licence and
//! never stores it.
//!
//! What goes wrong is told apart by who can fix it: [`Error::Input`](crate::Error::Input)
//! for a request or a setting that cannot be used, [`Error::Unsupported`](crate::Error::Unsupported)
//! for a system this provider or this package does not serve, and
//! [`Error::Runtime`](crate::Error::Runtime) with [`Cause::Service`](crate::Cause::Service)
//! when the vendor did not answer or refused.

mod axinom;
mod clearkey;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use utopia_client::{Client, HyperAdapter, PublicInternet};

pub use axinom::{Axinom, AxinomConfig};
pub use clearkey::ClearKey;

use crate::{Error, Protection, Result, System};

/// What a licence service is asked through, unless an adapter is handed another client:
/// the public internet alone, never past a redirect, and no longer than a device waits.
///
/// A service ends a connection it has not heard on for a while, and a request that
/// crosses the close is lost with it. A licence request can be asked again, since the
/// service keeps nothing of one, so that request is: once, on a new connection.
pub fn client() -> Client {
    Client::with_adapter(HyperAdapter::retry_reused(|_| true))
        .with_destinations(Arc::new(PublicInternet::new()))
        .with_connect_timeout(Duration::from_secs(5))
        .with_timeout(Duration::from_secs(15))
        .with_follow_redirects(false)
}

/// What a licence allows, where the vendor lets a request say so.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Policy {
    /// Seconds the licence stays valid for; zero leaves it to the vendor.
    pub duration: u32,
    /// Whether the device may keep the licence to play without asking again.
    pub persistent: bool,
}

/// A licence provider: the vendor, or the account at a vendor, that answers devices.
#[async_trait]
pub trait Drm: Send + Sync {
    /// Its name in lowercase, which is what a stored provider is told apart by.
    fn name(&self) -> &'static str;

    /// The systems it licenses, as it is configured.
    fn systems(&self) -> Vec<System>;

    /// The licence for `challenge`, the request a device's `system` made, carrying
    /// the key of `protection`.
    async fn license(
        &self,
        system: System,
        challenge: &[u8],
        protection: &Protection,
        policy: Option<&Policy>,
    ) -> Result<Vec<u8>>;

    /// The FairPlay application certificate, in DER, which a device needs before it
    /// can write a request. Only a provider that licenses FairPlay has one.
    fn certificate(&self) -> Result<Vec<u8>> {
        Err(Error::unsupported(format!("\"{}\" has no FairPlay certificate", self.name())))
    }
}

/// Refuses a `system` the provider does not license, or that cannot play what
/// `protection` encrypts.
fn serves(provider: &dyn Drm, system: System, protection: &Protection) -> Result<()> {
    if !provider.systems().contains(&system) {
        return Err(Error::unsupported(format!("\"{}\" does not license {}", provider.name(), system.name())));
    }
    if !protection.scheme().systems().contains(&system) {
        let scheme = protection.scheme().name();
        return Err(Error::unsupported(format!("\"{}\" cannot play {scheme}", system.name())));
    }
    Ok(())
}

/// The bytes that `hex` writes. A [`Key`](crate::Key) holds nothing but checked hex.
fn bytes(hex: &str) -> Vec<u8> {
    let digit = |byte: u8| (byte as char).to_digit(16).unwrap_or_default() as u8;
    hex.as_bytes().chunks(2).map(|pair| digit(pair[0]) << 4 | pair.get(1).map_or(0, |low| digit(*low))).collect()
}
