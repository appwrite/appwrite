pub mod delete;
pub mod get;
pub mod update;

use appwrite_core::database::documents::{self, Team};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

async fn team(ctx: &mut ActionContext<'_>, id: &str) -> Result<Team> {
    let team = documents::get::<Team>(&ctx.db()?, "teams", id).await?;
    team.ok_or_else(|| Error::new(ErrorType::TeamNotFound))
}
