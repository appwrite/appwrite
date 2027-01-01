//! Console members eligible for a monitor notice.

use std::collections::HashSet;

use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use utopia_database::{Database, Document, PermissionType, Query};

const PAGE_SIZE: i64 = 1_000;

pub async fn members(
    database: &Database,
    team: &str,
    project: &str,
    roles: &[String],
    users: &[String],
) -> Result<Vec<Document>> {
    if roles.is_empty() && users.is_empty() {
        return Ok(Vec::new());
    }

    let authorization = database.authorization();
    let mut recipients = HashSet::new();
    let mut cursor: Option<Document> = None;
    loop {
        let mut queries = vec![
            Query::equal("teamInternalId", [team]),
            Query::equal("confirm", [true]),
            Query::order_asc("$sequence", None),
            Query::limit(PAGE_SIZE),
        ];
        if let Some(after) = &cursor {
            queries.push(Query::cursor_after(after));
        }
        let page = authorization.skip(database.find("memberships", queries, PermissionType::Read)).await?;
        for member in &page {
            let membership = member.strings("roles");
            if !reaches(&membership, project) {
                continue;
            }
            let user = member.string_or_empty("userId");
            if roles.iter().any(|role| membership.contains(role)) || users.contains(&user) {
                recipients.insert(user);
            }
        }
        if page.len() < PAGE_SIZE as usize {
            break;
        }
        cursor = page.last().cloned();
    }
    if recipients.is_empty() {
        return Ok(Vec::new());
    }

    let users: Vec<String> = recipients.into_iter().collect();
    let queries = vec![Query::equal("$id", users.as_slice()), Query::limit(users.len() as i64)];
    Ok(authorization.skip(database.find("users", queries, PermissionType::Read)).await?)
}

/// An organization role reaches every project. Project-scoped roles only
/// apply to the project named in the role, including project IDs with hyphens.
fn reaches(roles: &[String], project: &str) -> bool {
    roles.iter().any(|role| match role.strip_prefix("project-") {
        None => true,
        Some(role) => !project.is_empty() && role.rsplit_once('-').is_some_and(|(scope, _)| scope == project),
    })
}
