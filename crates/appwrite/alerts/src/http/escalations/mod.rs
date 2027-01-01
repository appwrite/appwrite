use utopia_database::PermissionType;
use utopia_validators::object::{ArrayList, Json, Nullable, Range, Text};

use crate::http::*;

mod steps;

use crate::escalations::Step;
use steps::MAX_REPEAT;

const COLLECTION: &str = "escalations";

/// The `$sequence` of the organization the request names in `X-Appwrite-Organization`.
async fn organization(ctx: &ActionContext<'_>) -> Result<String> {
    let (_, sequence) = ctx.team().await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))?;
    Ok(sequence)
}

/// The `$id` and `$sequence` of the organization a write acts on. `Organization\Http\Init`
/// refuses a request that names none.
async fn named_organization(ctx: &ActionContext<'_>) -> Result<(String, String)> {
    ctx.team().await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))
}

/// The steps of a request, each naming roles the organization has and members it holds.
///
/// PHP: `Base::parseEscalation()`.
async fn parse_steps(db: &Database, team: &str, steps: &Value, added: &[&str]) -> Result<Vec<Step>> {
    let steps = steps::parse(steps, added)
        .map_err(|message| Error::with_message(ErrorType::GeneralArgumentInvalid, message))?;

    let user_ids = steps::user_ids(&steps);
    if !user_ids.is_empty() {
        let queries = vec![
            Query::equal("teamInternalId", [team]),
            Query::equal("userId", user_ids.clone()),
            Query::equal("confirm", [true]),
            Query::limit(i64::try_from(user_ids.len()).unwrap_or(i64::MAX)),
        ];
        let members = db.authorization().skip(db.find("memberships", queries, PermissionType::Read)).await?;
        let members: Vec<String> =
            members.iter().map(|member| member.get("userId").map(to_text).unwrap_or_default()).collect();
        let missing: Vec<&str> =
            user_ids.iter().filter(|user_id| !members.contains(*user_id)).map(String::as_str).collect();
        if !missing.is_empty() {
            return Err(Error::with_message(
                ErrorType::EscalationMemberNotFound,
                format!("Not members of the organization: {}.", missing.join(", ")),
            ));
        }
    }

    Ok(steps)
}

/// What the `search` attribute holds: the chosen ID and the name.
fn search(id: &str, name: &str) -> String {
    [id, name].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The ID of a new escalation, read after the group's [`Init`].
struct NewId;

impl Parameter for NewId {
    fn metadata(&self) -> Value {
        Field::CustomId.metadata()
    }
}

impl Input for NewId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Init::Console.run(&context.project)?;
        let db = context.platform_db()?;
        context.required_str(name, &validators::ProjectCustomId(db.max_uid_length()))
    }
}

struct Name;

impl Parameter for Name {
    fn metadata(&self) -> Value {
        Field::Name.metadata()
    }
}

impl Input for Name {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &Text::new(128))
    }
}

struct Steps;

impl Parameter for Steps {
    fn metadata(&self) -> Value {
        Field::Steps.metadata()
    }
}

impl Input for Steps {
    type Output = Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        context.required(name, &ArrayList::new(Json, LIMIT_ARRAY_PARAMS_SIZE))
    }
}

struct Repeat;

impl Parameter for Repeat {
    fn metadata(&self) -> Value {
        Field::Repeat.metadata()
    }
}

impl Input for Repeat {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let repeat = context.optional(name, json!(0), &Range::new(0, MAX_REPEAT))?;
        Ok(Range::value(&repeat).unwrap_or(0))
    }
}

/// A name an update may leave out.
struct NewName;

impl Parameter for NewName {
    fn metadata(&self) -> Value {
        Field::UpdateName.metadata()
    }
}

impl Input for NewName {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(match context.optional(name, Value::Null, &Nullable(Text::new(128)))? {
            Value::String(name) => Some(name),
            _ => None,
        })
    }
}

/// Steps an update may leave out.
struct NewSteps;

impl Parameter for NewSteps {
    fn metadata(&self) -> Value {
        Field::UpdateSteps.metadata()
    }
}

impl Input for NewSteps {
    type Output = Option<Value>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let steps = context.optional(name, Value::Null, &Nullable(ArrayList::new(Json, LIMIT_ARRAY_PARAMS_SIZE)))?;
        Ok((!steps.is_null()).then_some(steps))
    }
}

/// Repeats an update may leave out.
struct NewRepeat;

impl Parameter for NewRepeat {
    fn metadata(&self) -> Value {
        Field::UpdateRepeat.metadata()
    }
}

impl Input for NewRepeat {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let repeat = context.optional(name, Value::Null, &Nullable(Range::new(0, MAX_REPEAT)))?;
        Ok(Range::value(&repeat))
    }
}

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod update;
