//! Teams write parameters and shared persistence.
use serde_json::{Value, json};

use utopia_database::Document;

use appwrite_core::database::documents::Team;
use appwrite_core::platform::params::{Input, Parameter, RequiredText};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::validators::{LIMIT_ARRAY_PARAMS_SIZE, LIMIT_ROLE_LENGTH};
use appwrite_core::{Error, ErrorType, Result};

pub(super) enum Field {
    Name,
    OwnerRoles,
    MembershipRoles,
}

pub(super) struct Optional(pub(super) Kind);

pub(super) enum Kind {
    Phone,
    Redirect,
    CustomId,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Name => json!({"validator": "Text", "max": 128, "default": null}),
            Self::OwnerRoles => json!({
                "validator": "Roles", "max": LIMIT_ARRAY_PARAMS_SIZE, "length": LIMIT_ROLE_LENGTH,
                "default": ["owner"], "optional": true,
            }),
            Self::MembershipRoles => json!({
                "validator": "Roles", "max": LIMIT_ARRAY_PARAMS_SIZE, "length": LIMIT_ROLE_LENGTH,
                "default": [], "injections": ["project"], "example": r#"["editor"]"#,
            }),
        }
    }
}

impl Parameter for Optional {
    fn metadata(&self) -> Value {
        match self.0 {
            Kind::Phone => json!({"validator": "Phone", "default": "", "optional": true}),
            Kind::Redirect => json!({
                "validator": "Redirect", "default": "", "optional": true, "injections": ["redirectValidator"],
            }),
            Kind::CustomId => json!({"validator": "CustomId", "default": "", "optional": true}),
        }
    }
}

/// PHP declares a null SDK default for this required text field.
pub(super) struct TeamName;

impl Parameter for TeamName {
    fn metadata(&self) -> Value {
        Field::Name.metadata()
    }
}

impl Input for TeamName {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        RequiredText(128).read(context, name)
    }
}

/// Persist only the changed fields. The database checks update permission
/// independently of the read used to hide inaccessible teams.
pub(super) async fn update_team(context: &mut ActionContext<'_>, id: &str, changes: Document) -> Result<Team> {
    let db = context.db()?;
    context.commit();
    let updated = db.update_document("teams", id, changes).await?;
    if updated.is_empty() {
        return Err(Error::new(ErrorType::TeamNotFound));
    }
    context.event_param("teamId", updated.id().to_owned());
    Ok(Team::from(&updated))
}

pub(super) struct Roles;

impl Parameter for Roles {
    fn metadata(&self) -> Value {
        Field::MembershipRoles.metadata()
    }
}

impl Input for Roles {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let roles = context.required(name, &appwrite_core::validators::roles())?;
        serde_json::from_value(roles).map_err(|_| Error::invalid_param(name, "Expected an array of roles."))
    }
}

pub(super) struct OwnerRoles;

impl Parameter for OwnerRoles {
    fn metadata(&self) -> Value {
        Field::OwnerRoles.metadata()
    }
}

impl Input for OwnerRoles {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let roles = context.optional(name, json!(["owner"]), &appwrite_core::validators::roles())?;
        let mut roles: Vec<String> =
            serde_json::from_value(roles).map_err(|_| Error::invalid_param(name, "Expected an array of roles."))?;
        if !roles.iter().any(|role| role == "owner") {
            roles.push("owner".to_owned());
        }
        Ok(roles)
    }
}

impl Input for Optional {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        match self.0 {
            Kind::Phone => {
                Ok(context.optional_str(name, "", &appwrite_core::validators::Phone::default())?.unwrap_or_default())
            }
            Kind::CustomId => {
                Ok(context.optional_str(name, "", &appwrite_core::validators::CustomId)?.unwrap_or_default())
            }
            Kind::Redirect => {
                let Some(value) = context.param(name).filter(|value| !value.is_null()) else {
                    return Ok(String::new());
                };
                let url = value.as_str().ok_or_else(|| Error::invalid_param(name, "Invalid URI."))?;
                context.validate_redirect(url).map_err(|error| Error::invalid_param(name, &error))?;
                Ok(url.to_owned())
            }
        }
    }
}
