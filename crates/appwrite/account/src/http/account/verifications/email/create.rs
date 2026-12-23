//! `POST /v1/account/verifications/email`: `Modules/Account/Http/Account/Verifications/Email/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents;
use appwrite_core::params;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::template::with_query;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::verifications::{issue, respond};
use crate::http::inputs::RedirectUrl;
use crate::links::{LinkMail, base_template, link_mail};
use crate::{ACCOUNT, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

params! { Params {
    url: param!("url", RedirectUrl(false), "URL to redirect the user back to your app from the verification email. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/verifications/email",
    aliases: &["/v1/account/verification"],
    name: "createEmailVerification",
    sdk: "createEmailVerification",
    scopes: ACCOUNT,
    event: "users.[userId].verification.[tokenId].create",
    audit: audit("verification.create", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Create email verification",
    description: "/docs/references/account/create-email-verification.md",
    group: "verification",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "token")],
    sdk_options: SdkOptions::CurrentFirst,
    sdk_current: "createEmailVerification",
    sdk_aliases: &[("createVerification", "1.8.0")],
    serve: Rust(action)
);

/// `POST /v1/account/verifications/email`: a link that proves the account's address, mailed to
/// it, back to `url` on an allowed host.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let url = params.url;
    if context.config().smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP Disabled"));
    }
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    let email = user.email.clone().unwrap_or_default().to_lowercase();
    if email.is_empty() {
        return Err(Error::new(ErrorType::UserEmailNotFound));
    }
    if user.email_verification == Some(true) {
        return Err(Error::new(ErrorType::UserEmailAlreadyVerified));
    }

    let secret = proofs::token(256)?;
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_CONFIRM).format_tz();
    let token = crate::base::token_document(
        context,
        &user.id,
        documents::internal_id(&user.sequence),
        proofs::TOKEN_TYPE_VERIFICATION,
        &proofs::token_hash(&secret)?,
        expire.as_str().into(),
    );
    let token = issue(context, &user, &email, token).await?;

    let link = with_query(&url, &[("userId", &user.id), ("secret", &secret), ("expire", &expire)]);
    let base = base_template(context)?;
    let mail = link_mail(
        context,
        LinkMail {
            kind: "verification",
            template: "verification",
            base: &base,
            email: user.email.as_deref().unwrap_or(""),
            name: user.name.as_deref().unwrap_or(""),
            user: user.name.clone().map(Json::String).unwrap_or(Json::Null),
            redirect: &link,
            heading: true,
        },
    )?;
    context.enqueue_mail(&mail).await;
    if mail.smtp.is_empty() {
        context.metric("auth.method.email", 1);
    }
    Ok(respond(context, &token, Some(&secret), "", true))
}
