pub mod api;
pub mod delete;
pub mod function;
pub mod get;
pub mod list;
pub mod redirect;
pub mod site;
pub mod status;

use crate::model::Rule;
use appwrite_core::Result;
use appwrite_core::bus::events::RuleUpdated;
use appwrite_core::platform::{ActionContext, Reply};
use utopia_database::{Database, Document};

async fn update_rule(ctx: &mut ActionContext<'_>, platform: &Database, id: &str, fields: Document) -> Result<Reply> {
    ctx.commit();
    let rule = platform.authorization().skip(platform.update_document("rules", id, fields)).await?;
    ctx.dispatch(&RuleUpdated { rule: rule.clone() }).await;
    ctx.event_param("ruleId", rule.id());
    // PHP enriches GET with certificate details. Updates return the stored rule directly.
    let model = Rule::read(&rule, &Document::default(), ctx.rule_attributes())?;
    Ok(ctx.ok(&model.render(ctx.render())))
}
