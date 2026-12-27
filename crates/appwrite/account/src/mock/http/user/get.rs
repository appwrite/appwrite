use crate::mock::{GROUPS, PUBLIC, user};
use appwrite_core::platform::{Labels, Route};

pub const ROUTE: Route = mock_route!("/v1/mock/tests/general/oauth2/user", "getOAuth2User", user);
