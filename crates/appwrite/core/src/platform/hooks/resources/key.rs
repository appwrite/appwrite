//! The `apiKey` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('apiKey'`; hooks.json `resource-key`).

use utopia_database::Database;

use super::team::load_team;
use crate::Result;
use crate::auth::{ApiKey, Owners};
use crate::database::project;
use crate::error::{Error, ErrorType};
use crate::platform::context::Context;

/// Decodes `X-Appwrite-Key` and requires the project, user or organization
/// header its type names. A key bound to the project an edition serves in
/// place of the one `named` (see [`crate::platform::Hooks::project`]) was
/// decoded against it, so it needs no header naming it. Returns the sequence of the organization that owns
/// an organization key (empty for other keys).
pub(in crate::platform) async fn resolve(
    context: &mut Context,
    platform_db: &Database,
    header_project: &str,
    named: &str,
    key_header: &str,
) -> Result<String> {
    let state = context.state.clone();
    // -- API key ---------------------------------------------------------------
    if !key_header.is_empty() {
        // The project's organization (`$team`) and its keys, for an
        // organization key.
        let organization = if key_header.starts_with("organization_") {
            match load_team(platform_db, context).await? {
                Some((id, sequence)) => {
                    let keys = project::owned_keys(platform_db, "teams", &sequence).await?;
                    Some((id, sequence, keys))
                }
                None => None,
            }
        } else {
            None
        };
        let account_user = context.user.as_ref().map(|u| u.id.clone()).unwrap_or_default();
        let owners = Owners {
            account: (!context.account_keys.is_empty())
                .then_some((account_user.as_str(), context.account_keys.as_slice())),
            organization: organization.as_ref().map(|(id, _, keys)| (id.as_str(), keys.as_slice())),
        };
        // A secret `Key::decode` refuses leaves no key: the auth hook
        // answers 401 for the header.
        let Some(key) = ApiKey::decode(&context.project, key_header, &state.config.signing_keys, &owners) else {
            return Ok(String::new());
        };
        let served = context.project.id != named && key.project_id == context.project.id;
        if !key.project_id.is_empty() && !served && (header_project.is_empty() || header_project != key.project_id) {
            return Err(Error::new(ErrorType::ProjectIdMissing));
        }
        let user_header = context.request.header_or_empty("x-appwrite-user");
        if !key.user_id.is_empty() && (user_header.is_empty() || user_header != key.user_id) {
            return Err(Error::new(ErrorType::UserIdMissing));
        }
        let organization_header = context.request.header_or_empty("x-appwrite-organization");
        if !key.team_id.is_empty() && (organization_header.is_empty() || organization_header != key.team_id) {
            return Err(Error::new(ErrorType::OrganizationIdMissing));
        }
        context.key = Some(key);
        // The organization's own sequence locks its keys' usage updates.
        return Ok(organization.map(|(_, sequence, _)| sequence).unwrap_or_default());
    }
    Ok(String::new())
}
