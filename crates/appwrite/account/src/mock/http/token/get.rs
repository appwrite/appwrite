use crate::mock::{GROUPS, PUBLIC, token};
use appwrite_core::platform::{Labels, Route};

pub const ROUTE: Route = mock_route!("/v1/mock/tests/general/oauth2/token", "getOAuth2Token", token);
