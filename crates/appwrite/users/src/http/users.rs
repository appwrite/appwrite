//! `POST/GET /v1/users`, `GET/DELETE /v1/users/:userId`.

use serde_json::{Value, json};
use utopia_auth::hashes::Plaintext;
use utopia_database::PermissionType;
use utopia_database::Query;
use utopia_http::Response;
use utopia_validators::object::{AllOf, Nullable, Text, Validator};

use appwrite_core::database::documents::{self, Target, User};
use appwrite_core::database::{LIMIT_COUNT, collections, filters};
use appwrite_core::platform::Context;
use appwrite_core::response::{UserListModel, UserModel};
use appwrite_core::validators::{CustomId, PasswordDictionary, PasswordStrength, Phone, uid};
use appwrite_core::{Error, ErrorType, Result};
use utopia_emails::EmailValidator;

use crate::base::{self, NewUser};

/// `POST /v1/users`.
pub async fn create(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &CustomId)?;
    let email = context.optional("email", Value::Null, &Nullable(EmailValidator::default()))?;
    let phone = context.optional("phone", Value::Null, &Nullable(Phone::default()))?;
    let state = context.state.clone();
    let password_validator = Nullable(AllOf::new(vec![
        Box::new(PasswordStrength::from_policy(context.project.auth("passwordStrength"), false))
            as Box<dyn Validator + '_>,
        Box::new(PasswordDictionary {
            dictionary: &state.dictionary,
            enabled: context.project.auth_bool("passwordDictionary", false),
            allow_empty: false,
            deny_list: context.project.auth_strings("passwordDictionaryDenyList"),
        }),
    ]));
    let password = context.optional("password", json!(""), &password_validator)?;
    let name = context.optional_str("name", "", &Text::new(128))?;

    let email = email.as_str().map(str::to_owned);
    let phone = phone.as_str().map(str::to_owned);
    let password = password.as_str().map(str::to_owned);

    let policy = context.project.auth("passwordPwned").cloned().unwrap_or(Value::Null);
    let enabled = policy.get("enabled").map(php_std::value::truthy).unwrap_or(true);
    let password_pwned = match password.as_deref() {
        Some(p) if !p.is_empty() && enabled => Some(context.state.pwned.is_pwned(p).await?),
        _ => None,
    };
    if password_pwned == Some(true) && policy.get("users").map(php_std::value::truthy).unwrap_or(false) {
        return Err(Error::new(ErrorType::UserPasswordPwned));
    }

    let user = base::create_user(
        context,
        NewUser { hash: Box::new(Plaintext::new()), user_id, email, password, phone, name, password_pwned },
    )
    .await?;
    Ok(context.created(&UserModel { user: &user, render: context.render() }))
}

/// `GET /v1/users`.
pub async fn list(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::USERS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    // The cursor only orders the list, and targets are loaded below for every user at once.
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    db.skip_filters(Some(skipped.as_slice()), base::resolve_cursor(&db, "users", &mut queries, "User")).await?;
    let (users, total) = db
        .skip_filters(Some(skipped.as_slice()), async {
            let users = db.find("users", queries.clone(), PermissionType::Read).await?;
            let total = if include_total { db.count("users", queries.clone(), Some(LIMIT_COUNT)).await? } else { 0 };
            Ok::<_, utopia_database::Error>((users, total))
        })
        .await?;
    let mut users: Vec<User> = documents::all(&users);

    if !users.is_empty() {
        let sequences: Vec<String> = users.iter().map(|u| u.sequence.to_string()).collect();
        let authorization = db.authorization();
        let targets = authorization
            .skip(db.find(
                "targets",
                vec![Query::equal("userInternalId", sequences), Query::limit(i64::MAX)],
                PermissionType::Read,
            ))
            .await?;
        for target in documents::all::<Target>(&targets) {
            if let Some(u) = users.iter_mut().find(|u| u.sequence.to_string() == target.user_internal_id) {
                u.targets.push(target);
            }
        }
    }

    Ok(context.ok(&UserListModel { total, users: &users, render: context.render() }))
}

/// `GET /v1/users/:userId`.
pub async fn get(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_or_404(context, &user_id).await?;
    Ok(context.ok(&UserModel { user: &user, render: context.render() }))
}

/// `DELETE /v1/users/:userId`.
pub async fn delete(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_for_change(context, &user_id, &[base::TARGETS]).await?;
    let db = context.db()?;
    // The delete reads the user back; nothing reads its sub-queries.
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    db.skip_filters(Some(skipped.as_slice()), db.delete_document("users", &user_id)).await?;
    context.mqtt_revoke(&user.id).await;
    base::delete_user_identities(&db, user.sequence).await?;
    base::delete_user_targets(&db, user.sequence).await?;
    context.delete_presences(&user).await;

    let document = json!({
        "$id": user.id,
        "$sequence": user.sequence.to_string(),
        "$collection": "users",
        "$permissions": user.permissions,
        "email": user.email,
        "phone": user.phone,
        "name": user.name,
    });
    let message = appwrite_core::event::delete_message(&context.project.message_payload(), "document", document);
    context.events.deletes.push(message);
    context.event_param("userId", user.id.clone());
    let payload = base::user_payload(context, &user);
    context.events.payload = Some(payload);
    Ok(context.no_content())
}
