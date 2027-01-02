//! Calls to a provider's API, answered by a local server: GitHubTest's
//! installation cases, and a pull request's fork status, ported.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use utopia_cache::{Cache, Memory, None as NoCache};
use utopia_vcs::{Adapter, Bitbucket, Error, Git, GitHub, GitLab, Gitea};

/// Answers every request with `status` and `body`, recording request heads.
async fn serve(status: u16, body: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut head = Vec::new();
            let mut buffer = [0; 4096];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buffer).await {
                    Ok(read) if read > 0 => head.extend_from_slice(&buffer[..read]),
                    _ => break,
                }
            }
            seen.lock().unwrap().push(String::from_utf8_lossy(&head).into_owned());
            // A Git remote without refs, whatever the API answers.
            let git = seen.lock().unwrap().last().is_some_and(|head| head.contains("/info/refs?"));
            let body = if git { "001f# service=git-receive-pack\n00000000" } else { body };
            let answer = format!(
                "HTTP/1.1 {status} Answer\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    (endpoint, requests)
}

/// A GitHub adapter for installation 7, its tokens already cached.
async fn github(endpoint: &str) -> GitHub {
    let cache = Arc::new(Cache::from_dyn(Arc::new(Memory::new())));
    cache.save("7", &r#"{"jwtToken":"jwt","accessToken":"token"}"#.into(), "", 0).await.unwrap();
    let mut github = GitHub::new(cache).with_endpoint(endpoint);
    github.initialize("7", "key", Some("1"), None, None).await.unwrap();
    github
}

#[tokio::test]
async fn an_installations_owner_is_asked_for_once() {
    let (endpoint, requests) = serve(200, r#"{"account":{"login":"acme"}}"#).await;
    let mut github = github(&endpoint).await;

    assert_eq!(github.owner_name("7", None).await.unwrap(), "acme");
    assert_eq!(github.owner_name("7", None).await.unwrap(), "acme");
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(requests.lock().unwrap()[0].starts_with("GET /app/installations/7 "));

    github.initialize("7", "key", Some("1"), None, None).await.unwrap();
    github.owner_name("7", None).await.unwrap();
    assert_eq!(requests.lock().unwrap().len(), 2, "a new initialization forgets the owners");
}

#[tokio::test]
async fn only_a_missing_installation_is_permanent() {
    let (endpoint, _) = serve(404, r#"{"message":"Not Found"}"#).await;
    assert!(matches!(github(&endpoint).await.owner_name("7", None).await, Err(Error::OwnerNotFound(_))));

    let (endpoint, requests) = serve(403, r#"{"message":"API rate limit exceeded"}"#).await;
    let github = github(&endpoint).await;
    for _ in 0..2 {
        let error = github.owner_name("7", None).await.unwrap_err();
        assert!(!matches!(error, Error::OwnerNotFound(_)));
        assert!(error.to_string().contains("Status: 403. Response: API rate limit exceeded"), "{error}");
    }
    assert_eq!(requests.lock().unwrap().len(), 2, "a failure is not remembered");
}

#[tokio::test]
async fn an_installations_repositories_are_counted_with_its_own_token() {
    let (endpoint, requests) = serve(200, r#"{"total_count":31,"repositories":[]}"#).await;
    assert_eq!(github(&endpoint).await.installation_repository_count().await.unwrap(), 31);
    assert!(requests.lock().unwrap()[0].to_lowercase().contains("authorization: bearer token"));

    for (status, body) in [(500, r#"{"total_count":31}"#), (200, r#"{"message":"odd"}"#)] {
        let (endpoint, _) = serve(status, body).await;
        assert!(github(&endpoint).await.installation_repository_count().await.is_err());
    }
}

/// A fork's pull request must not pass for the repository's own; without
/// both repositories it is unknown.
#[tokio::test]
async fn a_pull_requests_fork_status_comes_from_the_provider() {
    let cache = || Arc::new(Cache::from_dyn(Arc::new(NoCache)));
    let cases: [(&str, &str, Option<bool>); 3] = [
        (
            r#"{"iid":1,"source_project_id":2,"target_project_id":2}"#,
            r#"{"id":1,"source":{"repository":{"uuid":"{a}"}},"destination":{"repository":{"uuid":"{a}"}}}"#,
            Some(false),
        ),
        (
            r#"{"iid":1,"source_project_id":3,"target_project_id":2}"#,
            r#"{"id":1,"source":{"repository":{"uuid":"{b}"}},"destination":{"repository":{"uuid":"{a}"}}}"#,
            Some(true),
        ),
        (
            r#"{"iid":1,"source_project_id":null,"target_project_id":2}"#,
            r#"{"id":1,"source":{"repository":null},"destination":{"repository":{"uuid":"{a}"}}}"#,
            None,
        ),
    ];
    for (gitlab_body, bitbucket_body, external) in cases {
        let mut gitlab = GitLab::new(cache());
        gitlab.set_endpoint(&serve(200, gitlab_body).await.0);
        let mut bitbucket = Bitbucket::new(cache());
        bitbucket.set_endpoint(&serve(200, bitbucket_body).await.0);
        let adapters: [&mut dyn Adapter; 2] = [&mut gitlab, &mut bitbucket];
        for adapter in adapters {
            adapter.initialize("", "", None, Some("token"), None).await.unwrap();
            let pull_request = adapter.pull_request("acme", "web", 1).await.unwrap();
            assert_eq!(pull_request.to_json()["external"], serde_json::json!(external), "{}", adapter.name());
        }
    }
}

/// A space ends a request line, and `#` and `?` end a path: in a name they are neither.
#[tokio::test]
async fn a_path_or_ref_reaches_the_provider_whole() {
    let (endpoint, requests) = serve(200, "{}").await;
    let github = github(&endpoint).await;
    let _ = github.repository_content("o", "r", "my app/a#1?.json", "fix#12").await;
    let _ = github.latest_commit("o", "r", "feat/caf\u{e9} #1").await;
    let _ = github.pull_request_from_branch("o", "r", "feat/#1&2").await;
    let _ = github.repository_tree("o", "r", "feat/#1", true).await;
    let mut bitbucket = Bitbucket::new(Arc::new(Cache::from_dyn(Arc::new(NoCache))));
    bitbucket.set_endpoint(&endpoint);
    bitbucket.initialize("", "", None, Some("token"), None).await.unwrap();
    let _ = bitbucket.repository_content("o", "r", "a.json", "feat/#1").await;

    let requests = requests.lock().unwrap();
    assert!(requests[0].starts_with("GET /repos/o/r/contents/my%20app/a%231%3F.json?ref=fix%2312 "), "{}", requests[0]);
    assert!(requests[1].starts_with("GET /repos/o/r/commits/feat/caf%C3%A9%20%231?per_page=1 "), "{}", requests[1]);
    assert!(requests[2].starts_with("GET /repos/o/r/pulls?head=o:feat%2F%231%262&state=open"), "{}", requests[2]);
    assert!(requests[3].starts_with("GET /repos/o/r/git/trees/feat/%231?recursive=1 "), "{}", requests[3]);
    assert!(requests[4].starts_with("GET /repositories/o/r/refs/branches/feat/%231 "), "{}", requests[4]);
}

/// AdapterCallTest's repository ids and paths: an id is one segment, and `..` never leaves a repository.
#[tokio::test]
async fn an_id_or_path_cannot_name_another_resource() {
    let (endpoint, requests) = serve(200, r#"{"name":"app","path":"app","slug":"app"}"#).await;
    let cache = || Arc::new(Cache::from_dyn(Arc::new(NoCache)));
    let mut gitlab = GitLab::new(cache());
    gitlab.set_endpoint(&endpoint);
    let mut gitea = Gitea::new(cache());
    gitea.set_endpoint(&endpoint);
    let mut bitbucket = Bitbucket::new(cache());
    bitbucket.set_endpoint(&endpoint);
    let mut adapters: [(&str, Box<dyn Git>); 3] =
        [("/api/v4/projects", Box::new(gitlab)), ("/api/v1/repositories", Box::new(gitea)), ("", Box::new(bitbucket))];
    for (_, adapter) in &mut adapters {
        adapter.initialize("", "", None, Some("token"), None).await.unwrap();
    }
    let github = github(&endpoint).await;
    let [gitlab, gitea, bitbucket] = adapters;
    let plain: [(&str, &dyn Git); 3] =
        [("/repositories", &github), (gitlab.0, gitlab.1.as_ref()), (gitea.0, gitea.1.as_ref())];

    for (path, adapter) in plain {
        for (id, encoded) in [("42", "42"), ("42/app", "42%2Fapp"), ("a b", "a%20b"), ("../user", "..%2Fuser")] {
            assert_eq!(adapter.repository_name(id).await.unwrap(), "app");
            let request = requests.lock().unwrap().pop().unwrap();
            assert!(request.starts_with(&format!("GET {path}/{encoded} ")), "{request}");
        }
        for id in ["", ".", ".."] {
            assert!(matches!(adapter.repository_name(id).await, Err(Error::RepositoryNotFound(_))), "{path} {id}");
        }
    }
    for id in ["team/app", "team%2Fapp"] {
        assert_eq!(bitbucket.1.repository_name(id).await.unwrap(), "app");
        let request = requests.lock().unwrap().pop().unwrap();
        assert!(request.starts_with("GET /repositories/team/app "), "{request}");
    }
    for id in ["", "team", "team/", "/app", "team/app/src", "../app", "team/.."] {
        assert!(matches!(bitbucket.1.repository_name(id).await, Err(Error::RepositoryNotFound(_))), "{id}");
    }

    for (_, adapter) in [plain[0], plain[2]] {
        let missing = adapter.repository_content("o", "r", "../../user", "").await;
        assert!(matches!(missing, Err(Error::FileNotFound { .. })));
        assert!(adapter.list_repository_contents("o", "r", "../..", "").await.unwrap().is_empty());
        assert!(matches!(adapter.commit("o", "r", "../../x").await, Err(Error::RepositoryNotFound(_))));
        assert!(adapter.update_commit_status("r", "../x", "o", "success", "", "", "").await.is_err());
    }
    assert!(requests.lock().unwrap().is_empty(), "a refused id or path reaches no provider");
}

#[tokio::test]
async fn gogs_does_not_add_a_file_to_a_missing_branch() {
    // Its API can only write to the default branch, so another is pushed to. The remote has none.
    let (endpoint, requests) = serve(200, "{}").await;
    let mut gogs = Gitea::gogs(Arc::new(Cache::from_dyn(Arc::new(NoCache))));
    gogs.set_endpoint(&endpoint);
    gogs.initialize("", "", None, Some("token"), None).await.unwrap();

    let error = gogs.create_file("o", "r", "a.txt", b"a", "Add", "typo").await.unwrap_err();
    assert!(error.to_string().contains("branch typo not found"), "{error}");
    let requests = requests.lock().unwrap();
    assert!(!requests.iter().any(|request| request.starts_with("POST")), "{requests:?}");
}
