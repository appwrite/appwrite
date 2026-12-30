//! The `team` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('team'`; hooks.json `resource-team`).

use serde_json::Value;
use utopia_database::{Database, Query};
use utopia_http::Request;

use crate::Result;
use crate::database::Project;
use crate::platform::context::Context;
use crate::platform::{Group, Route};

/// The `team` resource: the organization that owns the project, or on the
/// console the one the route acts on: the one the edition `named`
/// ([`crate::platform::Hooks::organization`]), else the project of a
/// `/v1/projects/:projectId` route, the `teamId` param of `/v1/projects`,
/// or `X-Appwrite-Organization` on an `organization` group route. Empty
/// when there is none. Authorization is skipped.
///
/// A project's team is PHP's `findOne` by `teamInternalId`, read first as
/// the document its `teamId` names: that read goes through the document
/// cache, which a `findOne` never does, and gives the same team whenever its
/// sequence is the project's `teamInternalId`. Anything else (no `teamId`,
/// no such team, another sequence) falls back to the `findOne`.
pub(in crate::platform) async fn team(
    platform_db: &Database,
    project: &Project,
    route: &Route,
    request: &Request,
    path_params: &[(String, Value)],
    named: impl FnOnce() -> Option<String>,
) -> Result<utopia_database::Document> {
    let authorization = platform_db.authorization();
    let text = |document: &utopia_database::Document, key: &str| {
        document.get(key).map(utopia_database::value::to_text).unwrap_or_default()
    };
    let skipping = &authorization;
    let get = |collection: &'static str, id: String| async move {
        if id.is_empty() {
            return Ok(utopia_database::Document::default());
        }
        skipping.skip(platform_db.get_document(collection, &id, Vec::new(), false)).await
    };
    let (team_id, team_internal_id) = if !project.is_console() {
        (project.team_id.clone().unwrap_or_default(), project.team_internal_id.clone())
    } else if let Some(id) = named() {
        return Ok(get("teams", id).await?);
    } else {
        // The matched route's path; an unmatched request's URI.
        let path = if route.name() == "wildcard" { request.uri() } else { route.path() };
        let organization = request.header_or_empty("x-appwrite-organization");
        if path.starts_with("/v1/projects/:projectId") {
            // The matched route's own `projectId`, not the outer request's
            // `projectIdFromPath`: a GraphQL field rebuilds this resource for
            // its own route.
            let project_id = match path_params.iter().find(|(name, _)| name == "projectId") {
                Some((_, Value::String(id))) => id.clone(),
                Some((_, Value::Number(n))) => n.to_string(),
                _ => String::new(),
            };
            let project = get("projects", project_id).await?;
            (text(&project, "teamId"), text(&project, "teamInternalId"))
        } else if path == "/v1/projects" {
            let team_id = request.params().get("teamId").and_then(Value::as_str).unwrap_or_default().to_owned();
            return Ok(get("teams", team_id).await?);
        } else if route.has_group(Group::Organization) && !organization.is_empty() {
            return Ok(get("teams", organization.to_owned()).await?);
        } else {
            (String::new(), String::new())
        }
    };
    if team_internal_id.is_empty() {
        return Ok(utopia_database::Document::default());
    }
    let named = get("teams", team_id).await?;
    if !named.is_empty() && named.sequence().map(utopia_database::value::to_text).as_deref() == Some(&team_internal_id)
    {
        return Ok(named);
    }
    Ok(authorization
        .skip(platform_db.find_one("teams", vec![Query::equal("$sequence", [team_internal_id.as_str()])]))
        .await?)
}

/// The `$id` and `$sequence` of the `team` resource ([`team`]), `None` when
/// it is empty.
pub(in crate::platform) async fn load_team(
    platform_db: &Database,
    context: &Context,
) -> Result<Option<(String, String)>> {
    let named = || context.state.hooks.organization(context);
    let team =
        team(platform_db, &context.project, &context.route, &context.request, &context.path_params, named).await?;
    if team.is_empty() {
        return Ok(None);
    }
    let sequence = team.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    Ok(Some((team.id().to_owned(), sequence)))
}

#[cfg(test)]
mod team_tests {
    use std::sync::Arc;

    use bytes::Bytes;
    use utopia_database::{Attribute, Collection, Document, Value};

    use super::*;

    /// A platform database with an organization `t1` and its project `p1`.
    async fn platform() -> (Database, String) {
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
        let db = Database::new(Arc::new(utopia_database::adapter::memory::Memory::new()), cache);
        db.set_authorization(crate::database::Databases::unchecked());
        db.set_database("appwrite").set_namespace("_console");
        db.create(None).await.unwrap();
        for (id, attributes) in [
            ("teams", vec![Attribute::string("name", 128)]),
            ("projects", vec![Attribute::string("teamId", 64), Attribute::string("teamInternalId", 64)]),
        ] {
            let collection = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
            db.create_collection(collection).await.unwrap();
        }
        let mut team = Document::default();
        team.put("$id", Value::from("t1"));
        team.put("name", Value::from("Org"));
        let team = db.create_document("teams", team).await.unwrap();
        let sequence = team.sequence().map(utopia_database::value::to_text).unwrap_or_default();
        let mut project = Document::default();
        project.put("$id", Value::from("p1"));
        project.put("teamId", Value::from("t1"));
        project.put("teamInternalId", Value::from(sequence.as_str()));
        db.create_document("projects", project).await.unwrap();
        let mut other = Document::default();
        other.put("$id", Value::from("t2"));
        other.put("name", Value::from("Other"));
        db.create_document("teams", other).await.unwrap();
        (db, sequence)
    }

    fn route(path: &'static str, groups: &'static [Group]) -> Route {
        crate::route!(
            http::Method::GET, path, namespace: "", name: "route", sdk: "",
            scopes: &["global"], groups: groups, labels: crate::platform::Labels::NONE,
            action: crate::platform::hooks::wildcard::not_found,
        )
    }

    async fn team_of(
        db: &Database,
        project: &Project,
        route: &Route,
        target: &str,
        headers: &[(&str, &str)],
        path_params: &[(&str, &str)],
    ) -> String {
        let request = Request::new("GET", target, headers.iter().copied(), Bytes::new());
        let params: Vec<(String, serde_json::Value)> =
            path_params.iter().map(|(k, v)| (k.to_string(), serde_json::Value::String(v.to_string()))).collect();
        team(db, project, route, &request, &params, || None).await.unwrap().id().to_owned()
    }

    /// PHP's `team` resource: a project's own organization; on the console,
    /// the organization a projects route or an `organization` route names.
    #[utopia_async::test]
    async fn teams_follow_php() {
        let (db, sequence) = platform().await;
        let users = route("/v1/users", &[Group::Api, Group::Users]);
        let mut project = Project::empty();
        project.id = "p1".into();
        project.team_internal_id = sequence;
        assert_eq!(team_of(&db, &project, &users, "/v1/users", &[], &[]).await, "t1");
        project.team_internal_id = String::new();
        assert_eq!(team_of(&db, &project, &users, "/v1/users", &[], &[]).await, "");

        let mut console = Project::empty();
        console.id = Project::CONSOLE.into();
        let organization = [("x-appwrite-organization", "t1")];
        // Console routes name no organization...
        assert_eq!(team_of(&db, &console, &users, "/v1/users", &organization, &[]).await, "");
        // ...unless they act on a project,
        let project_route = route("/v1/projects/:projectId", &[Group::Api, Group::Projects]);
        let path = [("projectId", "p1")];
        assert_eq!(team_of(&db, &console, &project_route, "/v1/projects/p1", &[], &path).await, "t1");
        let missing = [("projectId", "missing")];
        assert_eq!(team_of(&db, &console, &project_route, "/v1/projects/missing", &[], &missing).await, "");
        // (the route's own `projectId`, whatever the URI, as a GraphQL field's route has it)
        assert_eq!(team_of(&db, &console, &project_route, "/v1/graphql", &[], &path).await, "t1");
        // list the projects of a `teamId`,
        let projects = route("/v1/projects", &[Group::Api, Group::Projects]);
        assert_eq!(team_of(&db, &console, &projects, "/v1/projects?teamId=t1", &[], &[]).await, "t1");
        assert_eq!(team_of(&db, &console, &projects, "/v1/projects", &organization, &[]).await, "");
        // or are in the `organization` group, with the header.
        let keys = route("/v1/organization/keys", &[Group::Api, Group::Organization]);
        assert_eq!(team_of(&db, &console, &keys, "/v1/organization/keys", &organization, &[]).await, "t1");
        assert_eq!(team_of(&db, &console, &keys, "/v1/organization/keys", &[], &[]).await, "");
    }

    /// The organization an edition names wins over CE's on the console, also when it is empty or
    /// no team has it. A project's own organization is never asked for.
    #[utopia_async::test]
    async fn an_edition_names_the_organization_of_a_console_route() {
        let (db, sequence) = platform().await;
        let mut console = Project::empty();
        console.id = Project::CONSOLE.into();
        let users = route("/v1/users", &[Group::Api, Group::Users]);
        let keys = route("/v1/organization/keys", &[Group::Api, Group::Organization]);
        let projects = route("/v1/projects", &[Group::Api, Group::Projects]);
        for (route, target) in [(&users, "/v1/users"), (&keys, "/v1/keys"), (&projects, "/v1/projects?teamId=t1")] {
            let request = Request::new("GET", target, [("x-appwrite-organization", "t1")], Bytes::new());
            for (named, expected) in [("t2", "t2"), ("", ""), ("missing", "")] {
                let team = team(&db, &console, route, &request, &[], || Some(named.to_owned())).await.unwrap();
                assert_eq!(team.id(), expected, "{target} named {named:?}");
            }
        }

        let mut project = Project::empty();
        project.id = "p1".into();
        project.team_internal_id = sequence;
        let request = Request::new("GET", "/v1/users", [("x-appwrite-organization", "t2")], Bytes::new());
        let team = team(&db, &project, &users, &request, &[], || unreachable!("asked for a project")).await.unwrap();
        assert_eq!(team.id(), "t1");
    }

    /// A project's `teamId` names its team only while that team still has
    /// the project's `teamInternalId`; otherwise the sequence decides, as
    /// PHP's `findOne` does.
    #[utopia_async::test]
    async fn a_project_team_is_its_team_id_only_with_its_sequence() {
        let (db, sequence) = platform().await;
        let users = route("/v1/users", &[Group::Api, Group::Users]);
        let mut project = Project::empty();
        project.id = "p1".into();
        project.team_internal_id = sequence;
        for (team_id, expected) in [(Some("t1"), "t1"), (Some("t2"), "t1"), (Some("missing"), "t1"), (None, "t1")] {
            project.team_id = team_id.map(str::to_owned);
            assert_eq!(team_of(&db, &project, &users, "/v1/users", &[], &[]).await, expected, "{team_id:?}");
        }
        // A sequence no team has: no team, whatever `teamId` names.
        project.team_internal_id = "999".into();
        project.team_id = Some("t1".into());
        assert_eq!(team_of(&db, &project, &users, "/v1/users", &[], &[]).await, "");
    }
}
