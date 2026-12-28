//! What every hosted provider's adapter answers alike: the shared cases of
//! `packages/vcs/tests/Base.php` over each provider's own payloads, and the
//! archive credentials of GitLabTest and GiteaBase, ported.

use std::sync::Arc;

use hmac::{Hmac, Mac};
use serde_json::{Value as Json, json};
use sha2::Sha256;
use utopia_cache::{Cache, None as NoCache};
use utopia_vcs::{Bitbucket, Git, GitHub, GitLab, Gitea, Value};

const COMMIT: &str = "def456";
const BLANK: &str = "0000000000000000000000000000000000000000";

fn cache() -> Arc<Cache> {
    Arc::new(Cache::from_dyn(Arc::new(NoCache)))
}

fn hmac_sha256(payload: &[u8], secret: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("any key length");
    mac.update(payload);
    hex::encode(mac.finalize().into_bytes())
}

/// A push of one commit to `branch`.
#[derive(Clone, Copy, Default)]
struct Push {
    branch: &'static str,
    created: bool,
    deleted: bool,
}

/// One provider: its adapter, how it names and signs deliveries, and the
/// payloads it sends.
struct Provider {
    adapter: Box<dyn Git>,
    event_header: &'static str,
    signature_header: &'static str,
    push_event: &'static str,
    pull_request_event: &'static str,
    repository_id: &'static str,
    /// Bitbucket names no files in a push.
    affected_files: &'static [&'static str],
    sign: fn(&[u8], &[u8]) -> String,
    push: fn(Push) -> Json,
    pull_request: fn(bool) -> Json,
}

const FILES: &[&str] = &["file1.txt", "file2.txt", "file3.txt"];

fn head_commit() -> Json {
    json!({
        "id": COMMIT,
        "message": "Test commit message",
        "url": "https://git.test/test-owner/test-repo/commit/def456",
        "author": {"name": "Test Author", "email": "author@example.com"},
        "added": ["file1.txt"],
        "removed": ["file2.txt"],
        "modified": ["file3.txt"],
    })
}

/// GitHub's repository, and Gitea's, which copies it.
fn github_repository() -> Json {
    json!({
        "id": 123,
        "name": "test-repo",
        "full_name": "test-owner/test-repo",
        "html_url": "https://git.test/test-owner/test-repo",
        "owner": {"name": "test-owner", "login": "test-owner"},
    })
}

fn github_push(push: Push) -> Json {
    json!({
        "created": push.created,
        "deleted": push.deleted,
        "ref": format!("refs/heads/{}", push.branch),
        "before": "abc123",
        "after": COMMIT,
        "repository": github_repository(),
        "installation": {"id": 1234},
        "head_commit": head_commit(),
        "commits": [head_commit()],
        "sender": {"login": "Test Author", "html_url": "https://git.test/a", "avatar_url": "https://git.test/a.png"},
    })
}

fn github_pull_request(external: bool) -> Json {
    let head = if external { "someone-else" } else { "test-owner" };
    json!({
        "action": "opened",
        "number": 42,
        "pull_request": {
            "id": 1,
            "number": 42,
            "state": "open",
            "html_url": "https://git.test/test-owner/test-repo/pull/42",
            "head": {
                "ref": "feature-branch",
                "sha": COMMIT,
                "label": format!("{head}:feature-branch"),
                "user": {"login": head},
                "repo": {"full_name": format!("{head}/test-repo")},
            },
            "base": {
                "ref": "main",
                "sha": "abc123",
                "label": "test-owner:main",
                "user": {"login": "test-owner"},
                "repo": {"full_name": "test-owner/test-repo"},
            },
            "user": {"login": head, "avatar_url": "https://git.test/a.png"},
        },
        "repository": github_repository(),
        "installation": {"id": 9876},
        "sender": {"login": head, "html_url": "https://git.test/a"},
    })
}

fn gitlab_project() -> Json {
    json!({
        "id": 123,
        "name": "test-repo",
        "namespace": "test-owner",
        "web_url": "https://git.test/test-owner/test-repo",
    })
}

/// A created or deleted branch has an all-zero sha on its missing side.
fn gitlab_push(push: Push) -> Json {
    json!({
        "object_kind": "push",
        "ref": format!("refs/heads/{}", push.branch),
        "before": if push.created { BLANK } else { "abc123" },
        "after": if push.deleted { BLANK } else { COMMIT },
        "checkout_sha": if push.deleted { "" } else { COMMIT },
        "project": gitlab_project(),
        "commits": if push.deleted { json!([]) } else { json!([head_commit()]) },
    })
}

fn gitlab_merge_request(external: bool) -> Json {
    json!({
        "object_kind": "merge_request",
        "project": gitlab_project(),
        "object_attributes": {
            "iid": 42,
            "title": "Test MR",
            "action": "open",
            "source_branch": "feature-branch",
            "target_branch": "main",
            "source_project_id": if external { 456 } else { 123 },
            "target_project_id": 123,
            "url": "https://git.test/mr/42",
            "last_commit": head_commit(),
        },
    })
}

fn bitbucket_repository() -> Json {
    json!({
        "uuid": "{repository}",
        "name": "test-repo",
        "full_name": "test-owner/test-repo",
        "workspace": {"slug": "test-owner"},
        "links": {"html": {"href": "https://bitbucket.org/test-owner/test-repo"}},
    })
}

/// A created branch has no old state and a deleted one no new state.
fn bitbucket_push(push: Push) -> Json {
    let state = json!({
        "type": "branch",
        "name": push.branch,
        "target": {
            "hash": COMMIT,
            "message": "Test commit message",
            "author": {"raw": "Test Author <author@example.com>"},
            "links": {"html": {"href": "https://bitbucket.org/test-owner/test-repo/commits/def456"}},
        },
    });
    json!({
        "actor": {"nickname": "octo"},
        "repository": bitbucket_repository(),
        "push": {"changes": [{
            "created": push.created,
            "closed": push.deleted,
            "old": if push.created { Json::Null } else { state.clone() },
            "new": if push.deleted { Json::Null } else { state },
        }]},
    })
}

fn bitbucket_pull_request(external: bool) -> Json {
    json!({
        "actor": {"nickname": "octo"},
        "repository": bitbucket_repository(),
        "pullrequest": {
            "id": 42,
            "title": "Test PR",
            "state": "OPEN",
            "source": {
                "branch": {"name": "feature-branch"},
                "commit": {"hash": COMMIT},
                "repository": {"uuid": if external { "{fork}" } else { "{repository}" }},
            },
            "destination": {"branch": {"name": "main"}, "repository": {"uuid": "{repository}"}},
        },
    })
}

fn providers() -> [Provider; 4] {
    [
        Provider {
            adapter: Box::new(GitHub::new(cache())),
            event_header: "x-github-event",
            signature_header: "x-hub-signature-256",
            push_event: "push",
            pull_request_event: "pull_request",
            repository_id: "123",
            affected_files: FILES,
            sign: |payload, secret| format!("sha256={}", hmac_sha256(payload, secret)),
            push: github_push,
            pull_request: github_pull_request,
        },
        Provider {
            adapter: Box::new(GitLab::new(cache())),
            event_header: "x-gitlab-event",
            signature_header: "x-gitlab-token",
            push_event: "Push Hook",
            pull_request_event: "Merge Request Hook",
            repository_id: "123",
            affected_files: FILES,
            sign: |_, secret| String::from_utf8(secret.to_vec()).expect("text"),
            push: gitlab_push,
            pull_request: gitlab_merge_request,
        },
        Provider {
            adapter: Box::new(Gitea::new(cache())),
            event_header: "x-gitea-event",
            signature_header: "x-gitea-signature",
            push_event: "push",
            pull_request_event: "pull_request",
            repository_id: "123",
            affected_files: FILES,
            sign: hmac_sha256,
            push: github_push,
            pull_request: github_pull_request,
        },
        Provider {
            adapter: Box::new(Bitbucket::new(cache())),
            event_header: "x-event-key",
            signature_header: "x-hub-signature",
            push_event: "repo:push",
            pull_request_event: "pullrequest:created",
            repository_id: "test-owner/test-repo",
            affected_files: &[],
            sign: |payload, secret| format!("sha256={}", hmac_sha256(payload, secret)),
            push: bitbucket_push,
            pull_request: bitbucket_pull_request,
        },
    ]
}

/// The one event of a delivery, as JSON.
fn event(provider: &Provider, name: &str, payload: &Json) -> Json {
    let events = provider.adapter.events(name, payload.to_string().as_bytes()).expect("parsed");
    assert_eq!(events.len(), 1, "{}", provider.adapter.name());
    Value::to_json(&events[0])
}

#[test]
fn webhooks_are_named_and_signed_as_the_provider_does() {
    let payload = br#"{"object_kind":"push","action":"push"}"#;
    let secret = b"my-webhook-secret";
    for provider in providers() {
        let adapter = &provider.adapter;
        let name = adapter.name();
        assert_eq!(adapter.event_header_name(), provider.event_header, "{name}");
        assert_eq!(adapter.signature_header_name(), provider.signature_header, "{name}");

        let signature = (provider.sign)(payload, secret);
        assert!(adapter.validate_webhook_event(payload, signature.as_bytes(), secret), "{name}");
        assert!(!adapter.validate_webhook_event(payload, b"not-the-signature", secret), "{name}");
        assert!(!adapter.validate_webhook_event(payload, b"", secret), "{name}");
        let other = (provider.sign)(payload, b"another-secret");
        assert!(!adapter.validate_webhook_event(payload, other.as_bytes(), secret), "{name}");
    }
}

#[test]
fn a_push_reports_its_commit_and_files() {
    for provider in providers() {
        let name = provider.adapter.name();
        let result =
            event(&provider, provider.push_event, &(provider.push)(Push { branch: "main", ..Push::default() }));
        for (key, expected) in [
            ("branch", "main"),
            ("repositoryId", provider.repository_id),
            ("repositoryName", "test-repo"),
            ("owner", "test-owner"),
            ("commitHash", COMMIT),
            ("headCommitMessage", "Test commit message"),
            ("headCommitAuthorName", "Test Author"),
            ("headCommitAuthorEmail", "author@example.com"),
        ] {
            assert_eq!(result[key], expected, "{name} {key}");
        }
        for key in ["headCommitUrl", "repositoryUrl", "branchUrl"] {
            assert!(result[key].as_str().is_some_and(|url| url.starts_with("https://")), "{name} {key}");
        }
        assert_eq!(result["branchCreated"], false, "{name}");
        assert_eq!(result["branchDeleted"], false, "{name}");

        let mut files: Vec<&str> =
            result["affectedFiles"].as_array().expect("a list").iter().filter_map(Json::as_str).collect();
        files.sort_unstable();
        assert_eq!(files, provider.affected_files, "{name}");
    }
}

#[test]
fn a_push_reports_a_created_or_deleted_branch() {
    for provider in providers() {
        let name = provider.adapter.name();
        for (created, deleted) in [(true, false), (false, true)] {
            let push = (provider.push)(Push { branch: "main", created, deleted });
            let result = event(&provider, provider.push_event, &push);
            assert_eq!(result["branchCreated"], created, "{name}");
            assert_eq!(result["branchDeleted"], deleted, "{name}");
        }
    }
}

#[test]
fn a_branch_named_like_a_ref_keeps_its_name() {
    for provider in providers() {
        let push = (provider.push)(Push { branch: "refs/heads/main", ..Push::default() });
        let result = event(&provider, provider.push_event, &push);
        assert_eq!(result["branch"], "refs/heads/main", "{}", provider.adapter.name());
    }
}

#[test]
fn a_pull_request_from_a_fork_is_external() {
    for provider in providers() {
        let name = provider.adapter.name();
        for external in [false, true] {
            let result = event(&provider, provider.pull_request_event, &(provider.pull_request)(external));
            assert_eq!(result["action"], "opened", "{name}");
            assert_eq!(result["branch"], "feature-branch", "{name}");
            assert_eq!(result["pullRequestNumber"], 42, "{name}");
            assert_eq!(result["repositoryId"], provider.repository_id, "{name}");
            assert_eq!(result["owner"], "test-owner", "{name}");
            assert_eq!(result["commitHash"], COMMIT, "{name}");
            assert_eq!(result["external"], external, "{name}");
        }
    }
}

#[test]
fn other_deliveries_are_refused_or_ignored() {
    for provider in providers() {
        let name = provider.adapter.name();
        assert!(provider.adapter.events(provider.push_event, b"invalid json").is_err(), "{name}");
        assert!(provider.adapter.events("unsupported_event", br#"{"test":"data"}"#).unwrap().is_empty(), "{name}");
    }
}

/// The URL reaches build jobs and their logs, so the token is only a header.
#[tokio::test]
async fn archive_urls_carry_no_credential() {
    let mut gitlab = GitLab::new(cache());
    gitlab.set_endpoint("https://gitlab.test");
    let mut gitea = Gitea::new(cache());
    gitea.set_endpoint("https://gitea.test");
    let adapters: [(Box<dyn Git>, &str); 2] =
        [(Box::new(gitlab), "Bearer archive-token"), (Box::new(gitea), "token archive-token")];
    for (mut adapter, authorization) in adapters {
        adapter.initialize("", "", None, Some("archive-token"), None).await.unwrap();
        for format in ["tarball", "zipball"] {
            let url = adapter.repository_presigned_url("owner", "repo", "feat/x", format).await.unwrap();
            assert!(!url.contains("token"), "{url}");
        }
        assert_eq!(
            adapter.repository_presigned_url_headers(),
            [("Authorization".to_owned(), authorization.to_owned())]
        );
    }
}
