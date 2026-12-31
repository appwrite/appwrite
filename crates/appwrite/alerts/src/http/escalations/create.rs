use appwrite_core::database::unique_id;
use appwrite_core::platform::Audit;
use utopia_database::Kind;

use super::{COLLECTION, Name, NewId, Repeat, Steps, named_organization, parse_steps, search, steps};
use crate::http::*;
use crate::model::Escalation;

params! { Params {
    id: param!("escalationId", NewId, "Escalation ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", Name, "Escalation name. Max length: 128 chars."),
    steps: param!("steps", Steps, "Steps notified in order while nobody acknowledges the alert. Each step is an object with `delay` (seconds to wait before the step, 0 to 2592000, default 0), `roles` (organization roles such as `owner` or `developer`) and `userIds` (organization members who accepted their invitation). A step names each role and member at most once and needs at least one of `roles` or `userIds`. Maximum of 100 steps."),
    repeat: param!("repeat", Repeat, "How many more times the steps run from the first while nobody acknowledges the alert, between 0 and 9. Each round starts a monitor's cooldown after the last step."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/organization/escalations",
    namespace: "organization", name: "createEscalation", sdk: "createEscalation",
    scopes: &["escalations.write", "monitors.write"],
    audit: Some(Audit { event: "escalation.create", resource: "escalation/{response.$id}" }),
    groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Create escalation",
    description: "Create an escalation for your organization. A monitor using it notifies the escalation's steps one after another while its alert fires, each by email, push and in the console, until a member acknowledges the alert or it resolves. Each step waits its `delay` in seconds, after the alert fires for the first step and after the previous step for the others, then notifies the members holding its `roles` and those named in `userIds`. With `repeat`, the steps run again from the first, a monitor's cooldown after the last step.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(201, "escalation")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, name, steps, repeat } = params;

    let (team_id, team) = named_organization(ctx).await?;
    let db = ctx.platform_db()?;
    let steps = parse_steps(&db, &team, &steps, ctx.alert_registry().roles).await?;
    let id = if id == "unique()" { unique_id() } else { id };

    let mut row = Document::default();
    row.put("$id", stored_id(&team, &id).as_str().into());
    row.put("$permissions", utopia_database::Value::from_json(&json!([])));
    row.put("escalationId", id.as_str().into());
    row.put("name", name.as_str().into());
    row.put("teamId", team_id.as_str().into());
    row.put("teamInternalId", team.as_str().into());
    row.put("steps", utopia_database::Value::from_json(&steps::stored(&steps)));
    row.put("repeat", utopia_database::Value::Int(repeat));
    row.put("search", search(&id, &name).as_str().into());

    ctx.commit();
    let escalation = match db.authorization().skip(db.create_document(COLLECTION, row)).await {
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::EscalationAlreadyExists)),
        result => result?,
    };

    Ok(ctx.created(&Escalation::from(&escalation)))
}
