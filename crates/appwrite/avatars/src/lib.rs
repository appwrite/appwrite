//! Shared avatars module for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod qr;
mod render;

mod http {
    use appwrite_core::platform::params::SdkOptions;
    pub const LOCATION_AUTH: SdkOptions = SdkOptions::LocationAuth(&["Project", "Environment", "ImpersonateUserId"]);
    pub mod avatars;
}

pub struct Avatars;

impl Module for Avatars {
    fn name(&self) -> &'static str {
        "avatars"
    }

    fn routes(&self) -> Vec<Route> {
        http::avatars::ROUTES.to_vec()
    }
}
