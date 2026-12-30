//! How a package is encrypted, and which DRM systems are told how to open it.

use crate::output::Output;
use crate::{Error, Key, Result};

/// A Common Encryption scheme: how the samples of a segment are encrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// AES-CTR over whole samples. Widevine and PlayReady play it; FairPlay does not.
    Cenc,
    /// AES-CBC over a pattern of blocks. The only scheme FairPlay plays, and the
    /// other systems play it too.
    Cbcs,
}

impl Scheme {
    /// Its four-character name, as manifests and packagers write it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cenc => "cenc",
            Self::Cbcs => "cbcs",
        }
    }

    /// The scheme with this name.
    pub fn named(name: &str) -> Option<Self> {
        [Self::Cenc, Self::Cbcs].into_iter().find(|scheme| scheme.name() == name)
    }

    /// The scheme a package laid out as `output` is encrypted with: `cbcs` for CMAF,
    /// whose segments Apple devices play, and `cenc` for DASH alone. Transport stream
    /// segments carry no Common Encryption, so HLS has none.
    pub fn of(output: &Output) -> Option<Self> {
        match output {
            Output::Hls(_) => None,
            Output::Dash(dash) if dash.master.is_some() => Some(Self::Cbcs),
            Output::Dash(_) => Some(Self::Cenc),
        }
    }

    /// The systems that play it.
    pub fn systems(self) -> &'static [System] {
        match self {
            Self::Cenc => &[System::Widevine, System::PlayReady, System::ClearKey],
            Self::Cbcs => &[System::Widevine, System::PlayReady, System::FairPlay, System::ClearKey],
        }
    }
}

/// A DRM system: who hands a device the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum System {
    /// Google's, in Chrome, Firefox and on Android.
    Widevine,
    /// Microsoft's, in Edge and on Windows, Xbox and many televisions.
    PlayReady,
    /// Apple's, in Safari and on its devices.
    FairPlay,
    /// The key in the clear, as the W3C defines it: for testing, never for content
    /// that is worth protecting.
    ClearKey,
}

impl System {
    /// Its name in lowercase.
    pub fn name(self) -> &'static str {
        match self {
            Self::Widevine => "widevine",
            Self::PlayReady => "playready",
            Self::FairPlay => "fairplay",
            Self::ClearKey => "clearkey",
        }
    }

    /// The system with this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::all().into_iter().find(|system| system.name() == name)
    }

    /// The UUID that stands for it in a `pssh` box and in a DASH manifest.
    pub fn id(self) -> &'static str {
        match self {
            Self::Widevine => "edef8ba9-79d6-4ace-a3c8-27dcd51d21ed",
            Self::PlayReady => "9a04f079-9840-4286-ab92-e65be0885f95",
            Self::FairPlay => "94ce86fb-07ff-4f43-adb8-93d2fa968ca2",
            Self::ClearKey => "1077efec-c0b2-4d02-ace3-3c1e52e2fb4b",
        }
    }

    /// The system this UUID stands for.
    pub fn identified(id: &str) -> Option<Self> {
        Self::all().into_iter().find(|system| system.id().eq_ignore_ascii_case(id))
    }

    fn all() -> [Self; 4] {
        [Self::Widevine, Self::PlayReady, Self::FairPlay, Self::ClearKey]
    }
}

/// What to encrypt a package with: the scheme, the key, and the systems whose
/// signalling is written into it.
#[derive(Debug, Clone)]
pub struct Protection {
    scheme: Scheme,
    key: Key,
    systems: Vec<System>,
}

impl Protection {
    /// Encrypts with `key`, for every system that plays `scheme`.
    ///
    /// A `cbcs` key needs an IV: FairPlay delivers it with the key, so it cannot be
    /// drawn for each sample.
    pub fn new(scheme: Scheme, key: Key) -> Result<Self> {
        if scheme == Scheme::Cbcs && key.iv().is_none() {
            return Err(Error::input("A cbcs key needs an IV"));
        }
        Ok(Self { scheme, key, systems: scheme.systems().to_vec() })
    }

    /// Signals these systems alone.
    pub fn systems(mut self, systems: impl IntoIterator<Item = System>) -> Result<Self> {
        let mut signalled = Vec::new();
        for system in systems {
            if !self.scheme.systems().contains(&system) {
                let name = self.scheme.name();
                return Err(Error::input(format!("\"{}\" cannot play {name}", system.name())));
            }
            if !signalled.contains(&system) {
                signalled.push(system);
            }
        }
        if signalled.is_empty() {
            return Err(Error::input("At least one DRM system has to be signalled"));
        }
        self.systems = signalled;
        Ok(self)
    }

    /// The scheme.
    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    /// The key.
    pub fn key(&self) -> &Key {
        &self.key
    }

    /// The systems signalled.
    pub fn signalled(&self) -> &[System] {
        &self.systems
    }
}

/// What an encrypted package says about itself, as its manifest was read back. All
/// of it is public: a player reads the same from the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signalling {
    /// The scheme the segments are encrypted with.
    pub scheme: Scheme,
    /// What each system is told, in the manifest's order.
    pub systems: Vec<Pssh>,
}

impl Signalling {
    /// What `system` is told, when the package signals it.
    pub fn system(&self, system: System) -> Option<&Pssh> {
        self.systems.iter().find(|pssh| pssh.system == system)
    }
}

/// What one DRM system needs to ask for the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pssh {
    /// Whose it is.
    pub system: System,
    /// The `pssh` box in base64; empty when the manifest names the system without
    /// one.
    pub data: String,
    /// PlayReady's header object in base64, which its players read in place of the
    /// box.
    pub header: Option<String>,
}

#[cfg(test)]
mod tests {
    use utopia_async::time::Duration;

    use super::*;
    use crate::{Dash, Hls};

    fn key(iv: Option<&str>) -> Key {
        Key::new("0123456789abcdef0123456789abcdef", "00112233445566778899aabbccddeeff", iv).unwrap()
    }

    #[test]
    fn the_layout_decides_the_scheme() {
        let of = |output: Output| Scheme::of(&output).map(Scheme::name);
        assert_eq!(of(Dash::new().into()), Some("cenc"));
        assert_eq!(of(Dash::cmaf().segment(Duration::from_secs(4)).into()), Some("cbcs"));
        assert_eq!(of(Hls::new().fragmented(true).into()), None);
        assert_eq!((Scheme::named("cbcs"), Scheme::named("cbc1")), (Some(Scheme::Cbcs), None));
    }

    #[test]
    fn a_system_is_known_by_name_and_by_uuid() {
        assert_eq!(System::named("playready"), Some(System::PlayReady));
        assert_eq!(System::named("PlayReady"), None);
        assert_eq!(System::identified("EDEF8BA9-79D6-4ACE-A3C8-27DCD51D21ED"), Some(System::Widevine));
        assert_eq!(System::identified("00000000-0000-0000-0000-000000000000"), None);
    }

    #[test]
    fn only_systems_that_play_the_scheme_are_signalled() {
        let iv = Some("0f0e0d0c0b0a09080706050403020100");
        let cenc = Protection::new(Scheme::Cenc, key(None)).unwrap();
        assert_eq!(cenc.signalled(), [System::Widevine, System::PlayReady, System::ClearKey]);
        assert_eq!(cenc.clone().systems([System::FairPlay]).unwrap_err().to_string(), "\"fairplay\" cannot play cenc");
        assert_eq!(cenc.clone().systems([]).unwrap_err().to_string(), "At least one DRM system has to be signalled");
        let one = cenc.systems([System::Widevine, System::Widevine]).unwrap();
        assert_eq!(one.signalled(), [System::Widevine]);

        assert_eq!(Protection::new(Scheme::Cbcs, key(None)).unwrap_err().to_string(), "A cbcs key needs an IV");
        let cbcs = Protection::new(Scheme::Cbcs, key(iv)).unwrap();
        assert!(cbcs.signalled().contains(&System::FairPlay));
    }
}
