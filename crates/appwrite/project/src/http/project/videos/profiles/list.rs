use super::COLLECTION;
use crate::http::project::*;
use crate::model::{VideoProfile, VideoProfileList};
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::platform::params::QueryList;
use appwrite_core::platform::{ActionContext, Reply};
use utopia_query::Method as Filter;

/// `APP_LIMIT_SUBQUERY`: a project's profiles fit in one page.
const LIMIT: i64 = 1000;

params! { Params {
    queries: param!("queries", QueryList(&collections::VIDEO_PROFILES, "VideoProfiles"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, codec, width, height, videoBitRate, audioBitRate, search"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/profiles",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles"],
    name: "listVideoProfiles", sdk: "listVideoProfiles",
    scopes: &["project.videos.profiles.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List video profiles",
    description: "/docs/references/project/list-video-profiles.md",
    group: "profiles", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProfileList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { mut queries, total } = params;

    queries.convert(&["videoBitRate", "audioBitRate"], stored_rate);
    queries.default_order_asc("height");
    queries.default_limit(LIMIT);

    let db = ctx.db()?;
    let authorization = db.authorization();
    authorization.skip(queries.resolve_cursor::<VideoProfile>(&db, COLLECTION, "Profile", |_| true)).await?;
    let (profiles, total) = authorization.skip(ctx.search_page(&db, COLLECTION, queries, total)).await?;

    Ok(ctx.ok(&VideoProfileList { total, profiles }))
}

/// A bit rate in a filter, in the stored kilobits. Between two of them, bounds round so that the filter
/// keeps its meaning.
fn stored_rate(filter: Filter, position: usize, bits: i64) -> i64 {
    let range = matches!(filter, Filter::Between | Filter::NotBetween);
    let floor = bits.div_euclid(1000);
    if bits % 1000 == 0 {
        return floor;
    }
    if matches!(filter, Filter::GreaterThanEqual | Filter::LessThan) || (range && position == 0) {
        return floor + 1;
    }
    if matches!(filter, Filter::GreaterThan | Filter::LessThanEqual) || range {
        return floor;
    }
    // No stored rate is that large, so equal never matches and notEqual always does.
    i64::MAX
}
