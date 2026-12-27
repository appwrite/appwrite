//! Who may read, update and delete a presence.
use appwrite_core::database::list_cache;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value as Json, json};
use utopia_database::validator::permissions::Permissions;
use utopia_database::value::to_text;
use utopia_database::{Document, Permission, PermissionType, Role, Value};
use utopia_validators::object::{Type, Validator};

const ALLOWED: [PermissionType; 4] =
    [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write];

/// The permissions a request sets, `None` to keep or default them.
pub struct Grants;
impl Parameter for Grants {
    fn metadata(&self) -> Json {
        json!({"validator":"Permissions","default":null,"optional":true,"max":LIMIT_ARRAY_PARAMS_SIZE,"allowed":["read","update","delete","write"]})
    }
}
impl Input for Grants {
    type Output = Option<Vec<String>>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let validator = GrantsValidator(Permissions::new(LIMIT_ARRAY_PARAMS_SIZE as i64, &ALLOWED));
        Ok(match context.optional(name, Json::Null, &validator)? {
            Json::Array(items) => Some(items.iter().filter_map(Json::as_str).map(str::to_owned).collect()),
            _ => None,
        })
    }
}

struct GrantsValidator(Permissions);
impl Validator for GrantsValidator {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Json) -> bool {
        self.0.is_valid(&Value::from_json(value))
    }

    fn is_array(&self) -> bool {
        true
    }

    fn kind(&self) -> Type {
        Type::Array
    }
}

/// Sets the presence's permissions: those given, or every one for `owner`. A user may grant only
/// roles they hold, and always keeps the right to update and delete their presence.
pub fn set(ctx: &ActionContext<'_>, presence: &mut Document, given: Option<Vec<String>>, owner: &str) -> Result<()> {
    let mut permissions = match given {
        Some(given) => Permission::aggregate(&given, &ALLOWED)?,
        None => ALLOWED.iter().map(|kind| Permission::new(*kind, Role::user(owner, "")).to_string()).collect(),
    };
    if !ctx.is_key() && !ctx.is_privileged() {
        check(ctx, &permissions)?;
        if let Some(user) = ctx.roles_user() {
            let role = Role::user(&user.id, "");
            for permission in [Permission::update(&role), Permission::delete(&role)] {
                if !permissions.contains(&permission) {
                    permissions.push(permission);
                }
            }
        }
    }
    permissions.sort();

    let permissions = Value::Array(permissions.iter().map(|permission| Value::from(permission.as_str())).collect());
    presence.put("permissionsHash", Value::from(list_cache::md5(&list_cache::json(&permissions)).as_str()));
    presence.put("$permissions", permissions);
    Ok(())
}

fn check(ctx: &ActionContext<'_>, permissions: &[String]) -> Result<()> {
    for permission in permissions {
        let permission = Permission::parse(permission)?;
        if permission.permission() == PermissionType::Write {
            continue;
        }
        if !ctx.authorization().has_role(&permission.role().to_string()) {
            let roles: Vec<String> = ctx.authorization().roles().iter().map(to_text).collect();
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                format!("Permissions must be one of: ({})", roles.join(", ")),
            ));
        }
    }
    Ok(())
}
