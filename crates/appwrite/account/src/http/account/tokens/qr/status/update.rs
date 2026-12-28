use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::ACCOUNT;
use crate::http::fields::Field::QrTokenStatus;

params! { spec Params {
    param!("tokenId", ProjectUid, "QR token ID, the `tokenId` query parameter of the scanned URL."),
    param!("status", QrTokenStatus, "New status of the QR token. Can be one of: approved, rejected."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 60, 3600)];

pub const ROUTE: Route = route!(
    PATCH "/v1/account/tokens/qr/:tokenId/status",
    name: "updateQRTokenStatus",
    sdk: "updateQRTokenStatus",
    scopes: ACCOUNT,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Update QR token status",
    description: "Approve or reject a QR token as the signed-in user. Approving lets the device that created the token sign in as this user: it exchanges the token ID and its secret for a session with [Create session](/docs/references/cloud/client-web/account#createSession). If the user has MFA enabled, they can only approve from a session that completed it, and the new session does not ask for a second factor again. Only a pending token that has not expired can be updated, and the first decision is final. Before approving, show the user the device details from [Get QR token](/docs/references/cloud/client-web/account#getQRToken).",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "qrToken")],
    serve: Php
);
