//! Authentication, roles and scopes (PHP: `app/controllers/shared/api.php`,
//! the `api` group's first init hook; hooks.json `auth`): the project in the
//! path, the role and scopes of the session, API key or console membership,
//! impersonation, products and service toggles, the scope check, blocked
//! users and MFA.

pub(in crate::platform) mod access;
mod admin;
mod keys;

use http::Method;
use php_std::json::Flags;
use serde_json::Value;
use utopia_database::Database;

use self::access::track_access;
use self::admin::admin_team;
use self::keys::{KeyOwner, track_key_usage};
use crate::Result;
use crate::auth::{KeyType, roles};
use crate::database::Project;
use crate::error::{Error, ErrorType};
use crate::platform::context::{Context, Mode};
use crate::platform::{Group, Impersonation};

/// The `api` group's authentication: `team_sequence` is the sequence of the
/// organization that owns an organization key (see the `apiKey` resource).
pub(in crate::platform) async fn auth(
    context: &mut Context,
    platform_db: &Database,
    header_project: &str,
    team_sequence: &str,
) -> Result<()> {
    let state = context.state.clone();
    // -- auth (shared/api.php) -----------------------------------------------
    // Project management under `/v1/projects/:projectId` acts on the project
    // in the path: no other project may be named.
    let path_project = project_id_from_path(context);
    if !path_project.is_empty() {
        for named in [header_project, context.project.id.as_str()] {
            if !named.is_empty() && named != Project::CONSOLE && named != path_project {
                return Err(Error::new(ErrorType::UserUnauthorized));
            }
        }
    }
    if !context.project_found {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }

    let mut role = if context.user.is_some() { roles::USERS } else { roles::GUESTS }.to_owned();
    let role_scopes = |role: &str| -> Vec<String> {
        state.hooks.role_scopes(role).unwrap_or_else(|| roles::scopes(role).into_iter().map(str::to_owned).collect())
    };
    let mut scopes: Vec<String> = role_scopes(&role);
    let mut authorization = true;
    let mut extra_roles: Vec<String> = Vec::new();
    // Email shown in scope errors ("User" when unknown).
    let mut actor_email: Option<String> =
        context.user.as_ref().map(|u| u.email.clone().unwrap_or_else(|| "User".to_owned()));
    let mut key_actor = false;
    let mut deferred_owner = None;

    if !context.request.header_or_empty("x-appwrite-key").is_empty() && context.key.is_none() {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }
    if let Some(key) = &context.key {
        if key.expired {
            return Err(Error::new(ErrorType::ProjectKeyExpired));
        }
        // Organization and account keys act through the Console API only, so they
        // are refused before the key is touched or audited. Organization scopes name
        // organization resources, and some share a name with a project scope
        // (monitors.*, keys.*): on any other project they would reach that project's
        // own routes in every project of the organization. Account keys would bring
        // the console user's roles into the project's data plane, where they could
        // collide with the project's own users and teams.
        if key.kind == KeyType::Organization && !context.project.is_console() {
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                "Organization API keys can only be used with the console project.",
            ));
        }
        if key.kind == KeyType::Account && !context.project.is_console() {
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                "Account API keys can only be used with the console project.",
            ));
        }
        role = key.role.clone();
        // Every key also holds `public`, which guests already have, so
        // endpoints open to anyone stay open to keys.
        scopes = key.scopes.clone();
        scopes.push("public".to_owned());
        if key.role == roles::KEYS {
            if matches!(key.kind, KeyType::Standard | KeyType::Ephemeral | KeyType::Dynamic)
                && key.project_id == context.project.id
            {
                authorization = false;
            }
            actor_email = Some(format!("app.{}@service.{}", context.project.id, context.hostname));
            key_actor = true;
        }
        if matches!(key.kind, KeyType::Standard | KeyType::Organization | KeyType::Account) {
            let Some(stored) = &key.stored else {
                return Err(Error::new(ErrorType::UserUnauthorized));
            };
            let owner = if !key.project_id.is_empty() {
                KeyOwner::Project
            } else if !key.user_id.is_empty() {
                KeyOwner::User {
                    id: key.user_id.clone(),
                    sequence: context.user.as_ref().map(|u| u.sequence.to_string()).unwrap_or_default(),
                }
            } else {
                KeyOwner::Team { id: key.team_id.clone(), sequence: team_sequence.to_owned() }
            };
            if context.route.labels().before_abuse.is_some() {
                deferred_owner = Some(owner);
            } else {
                track_key_usage(context, owner, stored).await;
            }
        }
        // An organization key acts as the organization's owner.
        if key.kind == KeyType::Organization {
            extra_roles.push(format!("team:{}", key.team_id));
            extra_roles.push(format!("team:{}/owner", key.team_id));
        }
    } else if let Some(team_id) = admin_team(context, platform_db).await? {
        let team_id = Some(team_id);
        let source = context.roles_user().cloned().unwrap_or_default();
        let admin_roles = source
            .memberships
            .iter()
            .find(|m| m.confirm == Some(true) && Some(&m.team_id) == team_id.as_ref())
            .map(|m| m.roles.clone())
            .unwrap_or_default();
        if admin_roles.is_empty() {
            return Err(Error::new(ErrorType::UserUnauthorized));
        }
        // On the console, project routes act on the project in the path.
        let project_id = if context.project.is_console() && context.route.path().starts_with("/v1/projects/:projectId")
        {
            path_project.clone()
        } else {
            context.project.id.clone()
        };
        scopes = vec!["teams.read".to_owned(), "projects.read".to_owned()];
        let project_prefix = format!("project-{project_id}");
        for admin_role in admin_roles {
            let team_wide = !admin_role.starts_with("project-");
            // Role names carry no '-', so everything before the last '-'
            // must be exactly `project-{projectId}`: a prefix match would
            // leak a grant on project `app2` to project `app`.
            let scope = admin_role.rfind('-').map_or("", |at| &admin_role[..at]);
            if team_wide || (project_id != Project::CONSOLE && scope == project_prefix) {
                let r =
                    if team_wide { admin_role.clone() } else { admin_role.rsplit('-').next().unwrap_or("").to_owned() };
                scopes.extend(role_scopes(&r));
                extra_roles.push(r.clone());
                role = r;
            }
        }
        // The console's project list and project read the platform
        // database, where permissions limit an admin to their projects.
        let projects =
            context.project.is_console() && matches!(context.route.path(), "/v1/projects" | "/v1/projects/:projectId");
        if !projects {
            authorization = false;
        }
    }

    let mut unique_scopes: Vec<String> = Vec::with_capacity(scopes.len());
    for s in scopes {
        if !unique_scopes.contains(&s) {
            unique_scopes.push(s);
        }
    }
    let mut scopes = unique_scopes;

    // Impersonators may discover users (list and get).
    let discovery =
        context.request.method() == Method::GET && matches!(context.route.path(), "/v1/users" | "/v1/users/:userId");
    if discovery
        && !key_actor
        && let Some(user) = &context.user
        && (user.impersonator == Some(true) || context.target_user.is_some())
        && !scopes.iter().any(|s| s == "users.read")
    {
        scopes.push("users.read".to_owned());
        // The grant is for discovery: password hashes stay hidden.
        context.hide_credentials = true;
    }

    // Reading users is not authority over their credentials. Minted keys are
    // exempt, as their minter could grant users.write and user migrations
    // read hashes with users.read; OAuth2 tokens only delegate their
    // holder's role.
    let minted_key = context.key.as_ref().is_some_and(|k| k.kind != KeyType::OAuth2);
    if scopes.iter().any(|s| s == "users.read") && !scopes.iter().any(|s| s == "users.write") && !minted_key {
        context.hide_credentials = true;
    }

    // Authorization roles.
    let mut all_roles = vec!["any".to_owned()];
    all_roles.extend(extra_roles);
    if !all_roles.contains(&role) {
        all_roles.push(role.clone());
    }
    if !key_actor {
        match context.roles_user() {
            Some(u) => all_roles.extend(u.roles()),
            None if context.key.is_none() => all_roles.push(roles::GUESTS.to_owned()),
            None => {}
        }
    }
    context.roles = all_roles;
    context.role = role;
    context.scopes = scopes;
    for r in &context.roles {
        context.authorization.add_role(r);
    }
    // An OAuth2 token of the project's owner, in admin mode, acts as the console's owner does.
    let oauth2_owner = context.key.as_ref().is_some_and(|k| k.kind == KeyType::OAuth2 && k.role == roles::OWNER);
    if oauth2_owner && context.user.is_some() && !context.project.is_console() && context.mode == Mode::Admin {
        authorization = false;
    }
    if !authorization {
        context.authorization.set_status(false);
    }

    // Admin requests must be able to read the project.
    if context.user.is_some() && !context.project.is_console() && context.mode == Mode::Admin && context.key.is_none() {
        let read_roles = context.project.read_roles();
        if !read_roles.iter().any(|r| context.roles.contains(r)) {
            return Err(Error::new(ErrorType::ProjectNotFound));
        }
    }

    let Some(check) = context.route.labels().before_abuse else {
        track_access(context).await;
        return authorize(context, key_actor, actor_email);
    };

    // Only an authorized caller may run the route's check. If PHP will serve the request,
    // leave all access timestamps and key SDKs to PHP too. An auth error stays local and
    // still records access as it did before this check.
    let allowed = authorize(context, key_actor, actor_email);
    if allowed.is_ok() {
        check(context).await?;
    }
    if let Some(owner) = deferred_owner
        && let Some(stored) = context.key.as_ref().and_then(|key| key.stored.as_ref())
    {
        track_key_usage(context, owner, stored).await;
    }
    track_access(context).await;
    allowed
}

fn authorize(context: &Context, key_actor: bool, actor_email: Option<String>) -> Result<()> {
    let state = &context.state;
    let role = &context.role;
    // Impersonation shows the target's account without letting the
    // impersonator change it: account writes are refused unless the route
    // allows them, and `deny` refuses a route on any method.
    if context.target_user.is_some() && !context.route.namespace().is_empty() {
        let impersonation = context.route.labels().impersonation;
        let account_write = context.route.namespace() == "account" && context.request.method() != Method::GET;
        if impersonation == Some(Impersonation::Deny) || (account_write && impersonation != Some(Impersonation::Allow))
        {
            return Err(Error::new(ErrorType::UserImpersonationReadOnly));
        }
    }

    // Account changes are refused in admin mode on a project, unless the
    // route's label allows them.
    if context.mode == Mode::Admin
        && !context.project.is_console()
        && context.user.is_some()
        && context.route.namespace() == "account"
        && *context.route.method() != Method::GET
        && !context.route.labels().admin_mode
    {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "Admin mode is not allowed for account changes"));
    }

    // Products an operator provisions (DocumentsDB, VectorsDB, embeddings)
    // are closed to everyone, keys included, until turned on.
    if !context.route.namespace().is_empty() && !product_enabled(&state.config.products, context.route.namespace()) {
        return Err(Error::new(ErrorType::GeneralServiceDisabled));
    }

    // Service and API toggles.
    let privileged_or_key = context.is_privileged() || context.is_key();
    let mut services =
        std::iter::once(context.route.namespace()).chain(context.route.labels().services.iter().copied());
    if !context.route.namespace().is_empty()
        && services.any(|service| context.project.service_disabled(&service.to_lowercase()))
        && !privileged_or_key
    {
        return Err(Error::new(ErrorType::GeneralServiceDisabled));
    }
    if context.project.api_disabled("rest") && !privileged_or_key {
        return Err(Error::new(ErrorType::GeneralApiDisabled));
    }

    // Scopes.
    if !context.route.scopes().iter().any(|s| context.scopes.iter().any(|x| x == s)) {
        let label = roles::label(role).or_else(|| state.hooks.role_label(role)).unwrap_or("").to_lowercase();
        let allowed = php_std::json::to_string(&context.route.scopes(), Flags::UNESCAPED_UNICODE)
            .unwrap_or_else(|_| "{}".to_owned());
        let email = actor_email.unwrap_or_else(|| "User".to_owned());
        return Err(Error::with_message(
            ErrorType::GeneralUnauthorizedScope,
            format!("{email} (role: {label}) missing scopes ({allowed})"),
        ));
    }

    if let Some(u) = context.roles_user().filter(|_| !key_actor) {
        if u.status == Some(false) {
            return Err(Error::new(ErrorType::UserBlocked));
        }
        if u.reset == Some(true) {
            return Err(Error::new(ErrorType::UserPasswordResetRequired));
        }
    }

    // MFA.
    if let Some(user) = context.user.as_ref().filter(|_| !key_actor) {
        let minimum = user.minimum_factors();
        if !context.route.has_group(Group::Mfa) {
            let impersonating = context.target_user.is_some();
            let factors = context.session.as_ref().map(|s| s.factors.len());
            if (impersonating && factors.is_none()) || factors.is_some_and(|f| f < minimum) {
                return Err(Error::new(ErrorType::UserMoreFactorsRequired));
            }
        }
    }
    Ok(())
}

/// The `projectIdFromPath` resource: the route's `projectId` when the
/// request path is under `/v1/projects`.
fn project_id_from_path(context: &Context) -> String {
    let path = context.request.route_path();
    path_project(&path, &context.path_params)
}

fn path_project(path: &str, params: &[(String, Value)]) -> String {
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    if segments.next() != Some("v1") || segments.next() != Some("projects") {
        return String::new();
    }
    match params.iter().find(|(k, _)| k == "projectId") {
        Some((_, Value::String(id))) => id.clone(),
        _ => String::new(),
    }
}

/// Whether the product behind an SDK namespace is on (any namespace but
/// the operator's products is).
fn product_enabled(products: &[(&str, bool)], namespace: &str) -> bool {
    let namespace = namespace.to_lowercase();
    products.iter().find(|(name, _)| *name == namespace).is_none_or(|(_, on)| *on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_from_path_only_under_projects() {
        let params = vec![("projectId".to_owned(), Value::String("p1".to_owned()))];
        assert_eq!(path_project("/v1/projects/p1/keys", &params), "p1");
        assert_eq!(path_project("//v1//projects/p1", &params), "p1");
        assert_eq!(path_project("/v1/users", &params), "");
        assert_eq!(path_project("/v1/projects", &[]), "");
    }

    #[test]
    fn products_are_closed_until_enabled() {
        let products = [("documentsdb", false), ("vectorsdb", true), ("embeddings", true)];
        assert!(!product_enabled(&products, "documentsdb"));
        assert!(!product_enabled(&products, "DocumentsDB"));
        assert!(product_enabled(&products, "vectorsdb"));
        assert!(product_enabled(&products, "users"));
    }
}
