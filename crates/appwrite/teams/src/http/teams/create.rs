use utopia_database::{Database, Document, Kind, Permission, Role, Value};
use utopia_http::Response;

use appwrite_core::database::{
    documents::{self, Team, User},
    unique_id,
};
use appwrite_core::platform::params::CustomId;
use appwrite_core::platform::{ActionContext, Audit, Route};
use appwrite_core::response::TeamModel;
use appwrite_core::{Error, ErrorType, Result, params};

use crate::WRITE;
use crate::http::write::{OwnerRoles, TeamName};

params! { Params {
    team_id: param!("teamId", CustomId, "Team ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", TeamName, "Team name. Max length: 128 chars."),
    roles: param!("roles", OwnerRoles, "Array of strings. Use this param to set the roles in the team for the user who created it. The default role is **owner**. A role can be any string. Learn more about [roles and permissions](https://appwrite.io/docs/permissions). Maximum of 100 roles are allowed, each 81 characters long."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/teams",
    name: "createTeam",
    sdk: "create",
    scopes: WRITE,
    summary: "Create team",
    description: "Create a new team. The user who creates the team will automatically be assigned as the owner of the team. Only the users with the owner role can invite new members, add new owners and delete or update the team.",
    group: "teams",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[(201, "team")],
    event: "teams.[teamId].create",
    audit: Audit { event: "team.create", resource: "team/{response.$id}" },
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        // Resolve unique() once, outside transaction retries.
        team_id,
        name,
        roles,
    } = params;

    let db = context.db()?;
    let limited = context.single_organization();
    let add_owner = !context.is_privileged() && !context.is_key();
    if (limited || add_owner) && context.user().is_none_or(|user| user.id.is_empty()) {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }
    if limited && organization_exists(&db).await? {
        return Err(Error::new(ErrorType::OrganizationCreationProhibited));
    }

    let id = if team_id == "unique()" { unique_id() } else { team_id };
    let team = new_team(&id, &name, add_owner);

    context.commit();
    let owner = context.user().filter(|_| add_owner);
    let created = context.with_organization_lock(insert(&db, team, owner, roles, limited)).await?;
    if let Some(user) = owner {
        db.purge_cached_document("users", &user.id).await?;
    }
    if let Some(id) = context.user().map(|user| user.id.clone()).filter(|id| !id.is_empty()) {
        context.event_param("userId", id);
    }
    context.event_param("teamId", created.id.clone());

    let attributes = context.team_attributes();
    let extension = context.team_model(&created);
    Ok(context.created(&TeamModel { team: &created, attributes, extension: extension.as_deref() }))
}

async fn organization_exists(db: &Database) -> utopia_database::Result<bool> {
    Ok(!db.authorization().skip(db.find_one("teams", Vec::new())).await?.is_empty())
}

fn new_team(id: &str, name: &str, add_owner: bool) -> Document {
    let owner = Role::team(id, "owner");
    let mut team = Document::default();
    team.put("$id", Value::from(id));
    team.put(
        "$permissions",
        documents::strings(&[
            Permission::read(&Role::team(id, "")),
            Permission::update(&owner),
            Permission::delete(&owner),
        ]),
    );
    team.put("labels", documents::strings(&[]));
    team.put("name", Value::from(name));
    team.put("total", Value::from(i64::from(add_owner)));
    team.put("prefs", Value::Object(Default::default()));
    team.put("search", Value::from(format!("{id} {name}").as_str()));
    team
}

/// The seeded total and the confirmed owner must commit together.
async fn insert(
    db: &Database,
    team: Document,
    owner: Option<&User>,
    roles: Vec<String>,
    limited: bool,
) -> Result<Team> {
    let membership_id = unique_id();
    let result = Box::pin(db.with_transaction(|| {
        let team = team.clone();
        let membership_id = &membership_id;
        let roles = &roles;
        Box::pin(async move {
            if limited && organization_exists(db).await? {
                return Ok(None);
            }
            let created = db.authorization().skip(db.create_document("teams", team)).await?;
            let created = Team::from(&created);
            if let Some(user) = owner {
                let member = owner_membership(membership_id, &created, user, roles);
                db.create_document("memberships", member).await?;
            }
            Ok(Some(created))
        })
    }))
    .await;
    match result {
        Ok(Some(team)) => Ok(team),
        Ok(None) => Err(Error::new(ErrorType::OrganizationCreationProhibited)),
        Err(error) if error.is_a(Kind::Duplicate) => Err(Error::new(ErrorType::TeamAlreadyExists)),
        Err(error) => Err(error.into()),
    }
}

fn owner_membership(id: &str, team: &Team, user: &User, roles: &[String]) -> Document {
    let member = Role::user(user.id.as_str(), "");
    let owner = Role::team(team.id.as_str(), "owner");
    let now = utopia_database::datetime::now();
    let mut row = Document::default();
    row.put("$id", Value::from(id));
    row.put(
        "$permissions",
        documents::strings(&[
            Permission::read(&member),
            Permission::read(&Role::team(team.id.as_str(), "")),
            Permission::update(&member),
            Permission::update(&owner),
            Permission::delete(&member),
            Permission::delete(&owner),
        ]),
    );
    row.put("userId", Value::from(user.id.as_str()));
    row.put("userInternalId", documents::internal_id(&user.sequence));
    row.put("teamId", Value::from(team.id.as_str()));
    row.put("teamInternalId", documents::internal_id(&team.sequence));
    row.put("roles", documents::strings(roles));
    row.put("invited", Value::from(now.as_str()));
    row.put("joined", Value::from(now.as_str()));
    row.put("confirm", Value::Bool(true));
    row.put("secret", Value::from(""));
    row.put("search", Value::from(format!("{id} {}", user.id).as_str()));
    row
}
