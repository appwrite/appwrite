use crate::http::*;

params! { Params {
    id: param!("reportId", PlatformUid, "Report ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/reports/:reportId",
    namespace: "advisor", name: "deleteReport", sdk: "deleteReport",
    scopes: &["reports.write"], event: Some("reports.[reportId].delete"),
    audit: Some(Audit { event: "report.delete", resource: "report/{request.reportId}" }),
    groups: GROUPS, labels: DELETE,
    summary: "Delete report",
    description: "Delete an analyzer report by its unique ID. Nested insights and CTA metadata are removed asynchronously by the deletes worker.\n",
    group: "reports", auth: AUTH, content_type: "", params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, Params { id }: Params) -> Result<Reply> {
    let db = ctx.platform_db()?;
    let row =
        db.skip_filters(Some(INSIGHTS_FILTER), db.get_document(REPORTS_COLLECTION, &id, Vec::new(), false)).await?;
    let report = Report::from(&row);
    if row.is_empty() || !report.belongs_to(&ctx.project().sequence) {
        return Err(Error::new(ErrorType::ReportNotFound));
    }
    ctx.commit();
    if !db.delete_document(REPORTS_COLLECTION, row.id()).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove report from DB"));
    }
    let message = appwrite_core::event::delete_message(
        &ctx.project().message_payload(),
        "report",
        utopia_database::Value::Array(row.plain_copy()).to_json(),
    );
    // The row is already gone. Never retry a publish with an unknown outcome here.
    ctx.publisher()
        .publish_value(&ctx.config().queue_deletes, message)
        .await
        .map_err(|_| Error::new(ErrorType::GeneralServerError))?;
    ctx.event_param("reportId", row.id());
    ctx.event_payload(&report);
    Ok(ctx.no_content())
}
