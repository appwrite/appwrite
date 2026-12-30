use appwrite_compute::removal;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::{Document, Value, datetime};
use utopia_http::Method;

use crate::http::find_function;
use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/functions/:functionId",
    namespace: "functions",
    name: "deleteFunction",
    sdk: "delete",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].delete"),
    audit: Some(Audit { event: "function.delete", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Delete function",
    description: "Delete a function by its unique ID.",
    group: "functions",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { function_id } = params;
    let db = context.db()?;
    let function = find_function(&db, &function_id).await?;

    context.commit();
    if !db.delete_document("functions", function.id()).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove function from DB"));
    }
    // A failed purge must not interrupt the clean-up. Its errors take precedence.
    let purge = context.purge_function_events(&db).await;

    // The scheduler stops running the function.
    let platform = context.platform_db()?;
    let schedule =
        platform.get_document("schedules", &function.string_or_empty("scheduleId"), Vec::new(), false).await?;
    if !schedule.is_empty() {
        let mut fields = Document::empty();
        fields.put("resourceUpdatedAt", Value::from(datetime::now().as_str()));
        fields.put("active", Value::Bool(false));
        platform.authorization().skip(platform.update_document("schedules", schedule.id(), fields)).await?;
    }

    context.event_param("functionId", function.id());
    removal::clean_up(context, "functions", "function", function).await?;
    purge?;

    Ok(context.no_content())
}
