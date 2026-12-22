use crate::mock::{GROUPS, PUBLIC, user_no_email};
use appwrite_core::platform::{Labels, Route};

pub const ROUTE: Route =
    mock_route!("/v1/mock/tests/general/oauth2/user-no-email", "getOAuth2UserNoEmail", user_no_email);
