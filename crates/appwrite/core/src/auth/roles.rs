//! Roles and their scopes (`app/config/roles.php`).

pub const GUESTS: &str = "guests";
pub const USERS: &str = "users";
pub const ADMIN: &str = "admin";
pub const DEVELOPER: &str = "developer";
pub const OWNER: &str = "owner";
pub const KEYS: &str = "keys";
/// The role an OAuth2 client has of its own.
pub const OAUTH2_CLIENT: &str = "oauth2_client";

/// The roles that say who is calling. No membership grants them.
pub const RESERVED: &[&str] = &[GUESTS, USERS, KEYS, OAUTH2_CLIENT];

const GUEST_SCOPES: &[&str] = &[
    "global",
    "public",
    "home",
    "console",
    "graphql",
    "sessions.write",
    "documents.read",
    "documents.write",
    "documentsdb.documents.read",
    "documentsdb.documents.write",
    "vectorsdb.documents.read",
    "vectorsdb.documents.write",
    "rows.read",
    "rows.write",
    "files.read",
    "files.write",
    "videos.read",
    "locale.read",
    "avatars.read",
    "executions.write",
];

const MEMBER_SCOPES: &[&str] = &[
    "global",
    "public",
    "home",
    "console",
    "graphql",
    "sessions.write",
    "account",
    "teams.read",
    "teams.write",
    "presences.read",
    "presences.write",
    "documents.read",
    "documents.write",
    "documentsdb.documents.read",
    "documentsdb.documents.write",
    "vectorsdb.documents.read",
    "vectorsdb.documents.write",
    "rows.read",
    "rows.write",
    "embeddings.write",
    "files.read",
    "files.write",
    "projects.read",
    "locale.read",
    "avatars.read",
    "avatars.write",
    "executions.read",
    "executions.write",
    "targets.read",
    "targets.write",
    "subscribers.write",
    "subscribers.read",
    "videos.read",
    "videos.write",
];

const ADMIN_SCOPES: &[&str] = &[
    "global",
    "public",
    "graphql",
    "sessions.write",
    "teams.read",
    "teams.write",
    "documents.read",
    "documents.write",
    "rows.read",
    "rows.write",
    "embeddings.write",
    "files.read",
    "files.write",
    "buckets.read",
    "buckets.write",
    "users.read",
    "users.write",
    "presences.read",
    "presences.write",
    "databases.read",
    "databases.write",
    "collections.read",
    "collections.write",
    "documentsdb.read",
    "documentsdb.write",
    "documentsdb.collections.read",
    "documentsdb.collections.write",
    "documentsdb.documents.read",
    "documentsdb.documents.write",
    "documentsdb.indexes.read",
    "documentsdb.indexes.write",
    "vectorsdb.read",
    "vectorsdb.write",
    "vectorsdb.collections.read",
    "vectorsdb.collections.write",
    "vectorsdb.documents.read",
    "vectorsdb.documents.write",
    "vectorsdb.indexes.read",
    "vectorsdb.indexes.write",
    "tables.read",
    "tables.write",
    "platforms.read",
    "platforms.write",
    "mocks.read",
    "mocks.write",
    "project.policies.read",
    "project.policies.write",
    "project.videos.profiles.read",
    "project.videos.profiles.write",
    "project.videos.drm.providers.read",
    "project.videos.drm.providers.write",
    "project.oauth2.read",
    "project.oauth2.write",
    "templates.read",
    "templates.write",
    "projects.write",
    "keys.read",
    "keys.write",
    "organization.projects.keys.read",
    "organization.projects.keys.write",
    "webhooks.read",
    "webhooks.write",
    "monitors.read",
    "monitors.write",
    "escalations.read",
    "escalations.write",
    "alerts.read",
    "alerts.write",
    "project.read",
    "project.write",
    "usage.read",
    "locale.read",
    "avatars.read",
    "avatars.write",
    "health.read",
    "functions.read",
    "functions.write",
    "sites.read",
    "sites.write",
    "log.read",
    "log.write",
    "executions.read",
    "executions.write",
    "rules.read",
    "rules.write",
    "migrations.read",
    "migrations.write",
    "vcs.read",
    "vcs.write",
    "targets.read",
    "targets.write",
    "providers.write",
    "providers.read",
    "messages.write",
    "messages.read",
    "topics.write",
    "topics.read",
    "subscribers.write",
    "subscribers.read",
    "tokens.read",
    "tokens.write",
    "schedules.read",
    "schedules.write",
    "stages.read",
    "stages.write",
    "insights.read",
    "insights.write",
    "reports.read",
    "reports.write",
    "videos.read",
    "videos.write",
    "reviews.read",
    "reviews.write",
];

const KEY_SCOPES: &[&str] = &["global", "health.read", "graphql"];

/// Scopes granted by a role.
pub fn scopes(role: &str) -> Vec<&'static str> {
    match role {
        GUESTS => GUEST_SCOPES.to_vec(),
        USERS => MEMBER_SCOPES.to_vec(),
        ADMIN | DEVELOPER => ADMIN_SCOPES.to_vec(),
        OWNER => MEMBER_SCOPES.iter().chain(ADMIN_SCOPES.iter()).copied().collect(),
        KEYS => KEY_SCOPES.to_vec(),
        _ => Vec::new(),
    }
}

/// Default scopes added to every project key.
pub fn key_scopes() -> &'static [&'static str] {
    KEY_SCOPES
}

/// Role label (lower-cased in scope errors).
pub fn label(role: &str) -> Option<&'static str> {
    Some(match role {
        GUESTS => "Guests",
        USERS => "Users",
        ADMIN => "Admin",
        DEVELOPER => "Developer",
        OWNER => "Owner",
        KEYS => "Applications",
        _ => return None,
    })
}

/// `User::isPrivileged`.
pub fn is_privileged(roles: &[String]) -> bool {
    roles.iter().any(|r| r == OWNER || r == DEVELOPER || r == ADMIN)
}

/// `User::isKey`.
pub fn is_key(roles: &[String]) -> bool {
    roles.iter().any(|r| r == KEYS)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texts a PHP array literal holds, one or more a line.
    fn texts(php: &str) -> Vec<&str> {
        php.lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .flat_map(|line| line.split('\'').skip(1).step_by(2))
            .collect()
    }

    /// The scopes of the list or the `array_merge()` of lists `php` starts with.
    fn listed<'a>(config: &'a str, php: &'a str) -> Vec<&'a str> {
        if let Some(list) = php.strip_prefix('[') {
            return texts(list.split_once(']').unwrap().0);
        }
        let merged = php.strip_prefix("\\array_merge(").unwrap_or_else(|| panic!("no list of scopes: {php}"));
        let names = merged.split_once(')').unwrap().0.split(',').map(str::trim);
        names
            .flat_map(|name| {
                let list = config.split_once(&format!("{name} = [")).unwrap_or_else(|| panic!("no list {name}")).1;
                texts(list.split_once("];").unwrap().0)
            })
            .collect()
    }

    #[test]
    fn the_roles_are_php_s() {
        let config = include_str!("../../../../../app/config/roles.php");
        let entries = config.split_once("return [").unwrap().1.split("User::ROLE_").skip(1);
        let mut names = Vec::new();
        for entry in entries {
            let name = entry.split_once(' ').unwrap().0.to_lowercase();
            let label = entry.split_once("'label' => '").unwrap().1.split_once('\'').unwrap().0;
            assert_eq!(super::label(&name), Some(label), "{name}");
            assert_eq!(scopes(&name), listed(config, entry.split_once("'scopes' => ").unwrap().1), "{name}");
            names.push(name);
        }
        assert_eq!(names, [GUESTS, USERS, ADMIN, DEVELOPER, OWNER, KEYS]);
    }
}
