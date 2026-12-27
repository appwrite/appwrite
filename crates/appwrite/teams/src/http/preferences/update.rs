use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::platform::params::{Assoc, Uid};
use appwrite_core::platform::{ActionContext, Audit, Route};
use appwrite_core::response::PreferencesModel;
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::WRITE;
use crate::http::teams::get::team_or_404;
use crate::http::write::update_team;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    prefs: param!("prefs", Assoc, "Prefs key-value JSON object."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/teams/:teamId/prefs",
    name: "updateTeamPreferences",
    sdk: "updatePrefs",
    scopes: WRITE,
    summary: "Update team preferences",
    description: "Update the team's preferences by its unique ID. The object you pass is stored as is and replaces any previous value. The maximum allowed prefs size is 64kB and throws an error if exceeded.",
    group: "teams",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("preferences")],
    event: "teams.[teamId].update.prefs",
    audit: Audit { event: "team.update", resource: "team/{request.teamId}" },
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        // The path ID takes precedence over any body field of the same name.
        team_id,
        prefs,
    } = params;

    let fields = match Value::from_json(&prefs) {
        Value::Array(fields) | Value::Object(fields) => fields,
        _ => return Err(Error::new(ErrorType::DocumentInvalidStructure)),
    };
    let prefs = Document::new(fields)
        .map_err(|error| Error::with_message(ErrorType::DocumentInvalidStructure, error.message().to_owned()))?;
    let team = team_or_404(context, &team_id).await?;

    let prefs = Value::Array(prefs.array_copy());
    // PHP answers with the request's preferences: a stored empty object reads back as a list.
    let answer = Some(prefs.to_json());
    let mut changes = Document::default();
    changes.put("prefs", prefs);

    update_team(context, &team.id, changes).await?;

    Ok(context.ok(&PreferencesModel::from(&answer)))
}
