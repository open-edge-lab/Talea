//! Le richieste di unione viste da un repository: quali sono, che cosa portano, e in che branch si provano.

mod trying;
mod writing;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{HostingKind, TestRequest};

use super::hosted::Team;

fn paths(files: &Value) -> Vec<&str> {
    let files = files.as_array().unwrap().iter();
    files.map(|file| file["path"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn the_requests_of_the_project_are_listed() {
    for kind in [HostingKind::GitHub, HostingKind::GitLab] {
        let team = Team::new(kind).await;
        let without_account = team.list().await;
        assert_eq!(without_account["kind"], "no_account");
        assert_eq!(without_account["server"], team.server.address());
        team.connect().await;
        team.server.add_request(TestRequest {
            title: "Something new".to_owned(),
            ..TestRequest::default()
        });
        let list = team.list().await;
        assert_eq!(
            (&list["kind"], &list["total"]),
            (&json!("found"), &json!(1))
        );
        assert_eq!(list["current"]["place"], team.place("team/app"));
        assert_eq!(
            (&list["current"]["remote"], &list["usual"]),
            (&json!("origin"), &json!("main"))
        );
        assert_eq!(list["requests"][0]["request"]["title"], "Something new");
        assert_eq!(list["requests"][0]["localBranch"], "topic");
        assert_eq!(list["projects"].as_array().unwrap().len(), 1);

        team.git(&[
            "remote",
            "set-url",
            "origin",
            "https://example.com/team/app",
        ]);
        assert_eq!(team.list().await, json!({ "kind": "no_service" }));
    }
}

/// Chi lavora in un fork propone le sue modifiche al progetto da cui nasce, anche se non è fra i remoti.
#[tokio::test]
async fn a_fork_shows_the_requests_of_its_source() {
    for kind in [HostingKind::GitHub, HostingKind::GitLab] {
        let team = Team::new(kind).await;
        team.connect().await;
        let fork = team.server.fork("team/app", "giulia/app");
        team.git(&["remote", "set-url", "origin", &fork]);
        team.server.add_request(TestRequest::default());
        team.server
            .commit("giulia/app", "mine", "mine.txt", "mine\n");
        team.server.add_request(TestRequest {
            number: 2,
            branch: "mine".to_owned(),
            fork: Some("giulia/app".to_owned()),
            ..TestRequest::default()
        });
        let list = team.list().await;
        assert_eq!(list["current"]["place"], team.place("team/app"));
        assert_eq!(list["current"]["remote"], Value::Null);
        let requests = list["requests"].as_array().unwrap();
        // Il branch dell'utente è nel suo fork. Per quello di un altro progetto non c'è un remoto da seguire.
        assert_eq!(requests[0]["localBranch"], "mine");
        let folder = if kind == HostingKind::GitHub {
            "pr"
        } else {
            "mr"
        };
        assert_eq!(requests[1]["localBranch"], format!("{folder}/1"));

        let projects = list["projects"].as_array().unwrap();
        let places: Vec<_> = projects.iter().map(|it| it["place"].clone()).collect();
        assert_eq!(places, [team.place("giulia/app"), team.place("team/app")]);
        let own = json!({ "place": team.place("giulia/app") });
        let own = team.bench.call("change_request.list", own).await;
        assert_eq!(
            (&own["total"], &own["projects"]),
            (&json!(0), &list["projects"])
        );
    }
}

#[tokio::test]
async fn what_a_request_changes_is_downloaded_only_once() {
    for kind in [HostingKind::GitHub, HostingKind::GitLab] {
        let team = Team::new(kind).await;
        team.connect().await;
        let commit = team.propose_from_fork(3);
        // Ciò che nel frattempo è arrivato in `main` non fa parte della richiesta.
        team.server
            .commit("team/app", "main", "later.txt", "later\n");
        let request = &team.read("team/app", 3).await["request"];
        assert_eq!(request["summary"]["head"], commit);
        let fetch = json!({
            "place": team.place("team/app"),
            "base": request["base"],
            "head": commit,
        });
        let fetched = team.bench.call("change_request.fetch", fetch.clone()).await;
        let files = team.bench.call("commit.files", fetched.clone()).await;
        assert_eq!(paths(&files), ["fix.txt"]);
        let counts = team.bench.call("commit.line_counts", fetched.clone()).await;
        assert_eq!(paths(&counts), ["fix.txt"]);
        let mut file = fetched.clone();
        file["path"] = json!("fix.txt");
        let difference = team.bench.call("diff.commit", file).await;
        assert_eq!(difference["kind"], "text");
        // Nessun branch è cambiato, e la seconda volta non serve la rete.
        assert_eq!(team.git(&["branch", "--list", "--all"]).lines().count(), 3);
        let asked = team.server.requests().len();
        let again = team.bench.call("change_request.fetch", fetch).await;
        assert_eq!(again, fetched);
        assert_eq!(team.server.requests().len(), asked);
    }
}

/// Un branch può chiamarsi come quello di una richiesta, e non c'entrare nulla.
/// Un repository può tenere i suoi hook fra i file. Quelli che porta una richiesta l'utente non li ha ancora visti.
#[tokio::test]
async fn the_page_of_a_request_belongs_to_the_service() {
    for (kind, page) in [
        (HostingKind::GitHub, "team/app/pull/12"),
        (HostingKind::GitLab, "team/app/-/merge_requests/12"),
    ] {
        let team = Team::new(kind).await;
        let open = |project: &str| {
            let place = json!({ "server": team.server.address(), "project": project });
            let page = json!({ "kind": "change_request", "place": place, "number": 12 });
            let page = json!({ "page": page });
            async { team.bench.call_general("page.open", page).await }
        };
        assert_eq!(open("team/app").await, Err(ErrorCode::AccountNotConnected));
        team.connect().await;
        open("team/app").await.unwrap();
        let opened = team.opened.lock().unwrap().pop();
        assert_eq!(opened, Some(format!("{}/{page}", team.server.address())));
        // Il nome di un progetto non può portare altrove.
        for project in [
            "../../evil",
            "team",
            "team/app?x=1",
            "team/app#x",
            "@evil/x",
        ] {
            assert_eq!(open(project).await, Err(ErrorCode::OperationInputInvalid));
        }
        assert_eq!(*team.opened.lock().unwrap(), Vec::<String>::new());
    }
}
