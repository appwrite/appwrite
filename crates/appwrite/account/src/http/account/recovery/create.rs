//! `POST /v1/account/recovery`: `Modules/Account/Http/Account/Recovery/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_emails::EmailValidator;
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::platform::ActionContext;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::template::with_query;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::recovery::{issue, respond};
use crate::links::{LinkMail, Redirect, base_template, link_mail};
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

pub const ROUTE: Route = route!(
    POST "/v1/account/recovery",
    name: "createRecovery",
    sdk: "createRecovery",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].recovery.[tokenId].create",
    audit: audit("recovery.create", ""),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `POST /v1/account/recovery`: a link that resets the password of the address's account,
/// mailed to it, back to `url` on an allowed host. An address without an account answers the
/// same and nothing is sent.
pub async fn action(context: &mut Context) -> Result<Response> {
    let email = context.required_str("email", &EmailValidator::default())?;
    let redirect = Redirect::of(context);
    let url = context.required_str("url", &redirect)?;
    if context.state.config.smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP Disabled"));
    }
    let email = email.to_lowercase();
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_RECOVERY).format_tz();
    let secret = proofs::token(256)?;
    let hash = proofs::token_hash(&secret)?;
    let issued = issue(context, &email, proofs::TOKEN_TYPE_RECOVERY, &hash, expire.as_str().into()).await?;

    let link = with_query(&url, &[("userId", &issued.user_id), ("secret", &secret), ("expire", &expire)]);
    let base = base_template(&ActionContext::new(context))?;
    if let Some(profile) = &issued.profile {
        let mail = link_mail(
            &ActionContext::new(context),
            LinkMail {
                kind: "recovery",
                template: "recovery",
                base: &base,
                email: profile.email.as_deref().unwrap_or(""),
                name: profile.name.as_deref().unwrap_or(""),
                user: profile.name.clone().map(Json::String).unwrap_or(Json::Null),
                redirect: &link,
                heading: false,
            },
        )?;
        mail.enqueue(context).await;
    }
    Ok(respond(context, &issued, &secret, ""))
}
