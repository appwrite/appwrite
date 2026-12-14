//! The `mode` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('mode'`; hooks.json `resource-mode`).

use super::query_or_header;
use crate::platform::context::{Context, Mode};

/// `default` or `admin` from the `mode` query parameter or `X-Appwrite-Mode`
/// (PHP's `Request::getMode()`; never the body); admin
/// when the project the request supplied is not the one it names (`named`,
/// PHP's `projectId`). An edition serving another project in place of the
/// named one (see [`crate::platform::Hooks::project`]) leaves the mode alone.
pub(in crate::platform) fn resolve(context: &mut Context, supplied_project: &str, named: &str) {
    let mode = query_or_header(&context.request, "mode", "x-appwrite-mode");
    context.mode = if mode == "admin" { Mode::Admin } else { Mode::Default };
    if !supplied_project.is_empty() && named != supplied_project {
        context.mode = Mode::Admin;
    }
}
