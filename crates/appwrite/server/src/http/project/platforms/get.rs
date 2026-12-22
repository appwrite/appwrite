use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/platforms/:platformId",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms/:platformId"],
    name: "getProjectPlatform", sdk: "getPlatform",
    scopes: &["platforms.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project platform",
    description: "Get a platform by its unique ID. This endpoint returns the platform's details, including its name, type, and key configurations.",
    group: "platforms", auth: &["Admin","Key"],
    params: GetPlatformParams, responses: &[ok!("platformWeb"), ok!("platformApple"), ok!("platformAndroid"), ok!("platformWindows"), ok!("platformLinux")],
    serve: Php,
);
