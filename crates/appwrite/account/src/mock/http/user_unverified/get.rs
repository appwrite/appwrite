use crate::mock::{GROUPS, PUBLIC, user_unverified};
use appwrite_core::platform::{Labels, Route};

pub const ROUTE: Route =
    mock_route!("/v1/mock/tests/general/oauth2/user-unverified", "getOAuth2UserUnverified", user_unverified);
