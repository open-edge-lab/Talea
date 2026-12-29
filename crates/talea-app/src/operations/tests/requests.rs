//! Le richieste di unione viste da un repository: quali sono, che cosa portano, e in che branch si provano.

mod writing;

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{HostingKind, HostingServer, TestRepository, TestRequest};

use super::bench::{Bench, blocked, done};
use crate::HostingServices;

/// Un progetto con un collega, Bruno, e il computer di Giulia.
struct Team {
    server: HostingServer,
    bench: Bench,
    /// Pagine aperte nel browser.
    opened: Arc<Mutex<Vec<String>>>,
}

impl Team {
    /// `team/app` ha `main` e `topic`, e Giulia ne ha una copia in cui non ha ancora fatto nulla.
    async fn new(kind: HostingKind) -> Self {
        Self::with(kind, |_| {}).await
    }

    async fn with(kind: HostingKind, prepare: impl FnOnce(&HostingServer)) -> Self {
        let server = HostingServer::start(kind);
        server.add_person("giulia", "Giulia Ferri");
        server.add_person("bruno", "Bruno Conti");
        let address = server.add_project("team/app", false);
        server.commit("team/app", "main", "app.txt", "first\n");
        server.commit("team/app", "topic", "topic.txt", "topic\n");
        prepare(&server);
        let test = TestRepository::unborn();
        test.git(&["remote", "add", "origin", &address]);
        test.git(&["fetch", "--quiet", "origin"]);
        test.git(&["reset", "--quiet", "--hard", "origin/main"]);
        // Un altro servizio, che qui non c'entra.
        let other = "http://127.0.0.1:9";
        let services = match kind {
            HostingKind::GitHub => (server.address(), other),
            HostingKind::GitLab => (other, server.address()),
        };
        let services = HostingServices::at(services).unwrap();
        let opened = Arc::default();
        let bench = Bench::with_services(test, services, Arc::clone(&opened)).await;
        Self {
            server,
            bench,
            opened,
        }
    }

    async fn connect(&self) {
        let service = match self.server.kind() {
            HostingKind::GitHub => "github",
            HostingKind::GitLab => "gitlab",
        };
        let token = self.server.give_personal_token("giulia");
        let account = json!({
            "service": service, "server": self.server.address(), "token": token,
        });
        let connecting = self
            .bench
            .call_general("account.connect_with_token", account);
        connecting.await.unwrap();
    }

    fn place(&self, project: &str) -> Value {
        json!({ "server": self.server.address(), "project": project })
    }

    async fn list(&self) -> Value {
        self.bench.call("change_request.list", json!({})).await
    }

    async fn read(&self, project: &str, number: u32) -> Value {
        let input = json!({ "place": self.place(project), "number": number });
        self.bench.call("change_request.read", input).await
    }

    async fn check_out(&self, number: u32, local_changes: &str) -> Value {
        let input = json!({
            "place": self.place("team/app"), "number": number, "localChanges": local_changes,
        });
        self.bench.call("change_request.check_out", input).await
    }

    /// Bruno propone un commit dalla sua copia, che il repository di Giulia non conosce.
    fn propose_from_fork(&self, number: u32) -> String {
        self.server.fork("team/app", "bruno/app");
        let commit = self.server.commit("bruno/app", "fix", "fix.txt", "fix\n");
        self.server.add_request(TestRequest {
            number,
            author: "bruno".to_owned(),
            branch: "fix".to_owned(),
            fork: Some("bruno/app".to_owned()),
            ..TestRequest::default()
        });
        commit
    }

    fn git(&self, arguments: &[&str]) -> String {
        self.bench.test.git(arguments)
    }

    fn branch(&self) -> String {
        self.git(&["branch", "--show-current"])
    }

    fn tip(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }
}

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

#[tokio::test]
async fn a_request_is_tried_in_a_branch_that_follows_it() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    team.server.add_request(TestRequest::default());
    // Un collega ha appena aggiunto un commit, che qui non è mai arrivato.
    let newest = team
        .server
        .commit("team/app", "topic", "topic.txt", "newer\n");
    assert_eq!(team.check_out(1, "keep").await, done(false));
    assert_eq!((team.branch(), team.tip()), ("topic".to_owned(), newest));
    let upstream = team.git(&["rev-parse", "--abbrev-ref", "topic@{upstream}"]);
    assert_eq!(upstream, "origin/topic");
    assert_eq!(
        team.check_out(1, "keep").await,
        json!({ "kind": "unchanged" })
    );

    // Ne arriva un altro mentre si lavora altrove.
    team.git(&["switch", "--quiet", "main"]);
    let newest = team
        .server
        .commit("team/app", "topic", "topic.txt", "newest\n");
    assert_eq!(team.check_out(1, "keep").await, done(false));
    assert_eq!((team.branch(), team.tip()), ("topic".to_owned(), newest));

    // I commit dell'utente restano dove sono, anche se il collega va avanti.
    team.bench.test.write("mine.txt", "mine\n");
    team.bench.test.commit("Mine");
    let mine = team.tip();
    team.server
        .commit("team/app", "topic", "topic.txt", "further\n");
    team.git(&["switch", "--quiet", "main"]);
    assert_eq!(team.check_out(1, "keep").await, done(false));
    assert_eq!((team.branch(), team.tip()), ("topic".to_owned(), mine));
}

#[tokio::test]
async fn a_request_from_a_fork_is_tried_in_a_branch_with_its_number() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    let first = team.propose_from_fork(7);
    assert_eq!(team.read("team/app", 7).await["localBranch"], "pr/7");
    assert_eq!(team.check_out(7, "keep").await, done(false));
    assert_eq!((team.branch(), team.tip()), ("pr/7".to_owned(), first));

    let second = team
        .server
        .commit("bruno/app", "fix", "fix.txt", "better\n");
    assert_eq!(team.check_out(7, "keep").await, done(false));
    assert_eq!((team.branch(), team.tip()), ("pr/7".to_owned(), second));

    // Annullando due volte si torna dov'era, e il branch non c'è più.
    for _ in 0..2 {
        team.bench.call("undo.last", json!({})).await;
    }
    assert_eq!(team.branch(), "main");
    assert_eq!(team.git(&["branch", "--list", "pr/*"]), "");
}

/// Un branch può chiamarsi come quello di una richiesta, e non c'entrare nulla.
#[tokio::test]
async fn a_branch_with_the_same_name_is_left_alone() {
    let team = Team::new(HostingKind::GitLab).await;
    team.connect().await;
    team.server.add_request(TestRequest::default());
    team.git(&["branch", "--no-track", "topic", "main"]);
    let mine = team.git(&["rev-parse", "topic"]);
    assert_eq!(team.check_out(1, "keep").await, done(false));
    assert_eq!(team.branch(), "mr/1");
    assert_eq!(team.git(&["rev-parse", "topic"]), mine);

    // Uno che lo segue con un altro nome, invece, è proprio lui.
    team.git(&["switch", "--quiet", "main"]);
    team.git(&["branch", "--quiet", "review", "--track", "origin/topic"]);
    assert_eq!(team.list().await["requests"][0]["localBranch"], "review");
    assert_eq!(team.check_out(1, "keep").await, done(false));
    assert_eq!(team.branch(), "review");
}

#[tokio::test]
async fn local_changes_are_not_lost_trying_a_request() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    team.propose_from_fork(7);
    team.bench.test.write("fix.txt", "mine\n");
    assert_eq!(team.check_out(7, "keep").await, blocked(&["fix.txt"]));
    assert_eq!(team.branch(), "main");
    assert_eq!(team.check_out(7, "put_aside").await, done(true));
    assert_eq!(team.branch(), "pr/7");
    assert_eq!(team.bench.test.read("fix.txt").unwrap(), b"fix\n");
    // Un file nuovo sta fra quelli non tracciati dello stash.
    assert_eq!(team.git(&["show", "stash@{0}^3:fix.txt"]), "mine");
}

/// Un repository può tenere i suoi hook fra i file. Quelli che porta una richiesta l'utente non li ha ancora visti.
#[tokio::test]
async fn trying_a_request_does_not_start_what_it_brings() {
    const HOOK: &str = ".githooks/post-checkout";
    let team = Team::with(HostingKind::GitHub, |server| {
        server.commit_script("team/app", "main", HOOK, "exit 0");
    })
    .await;
    team.connect().await;
    team.git(&["config", "core.hooksPath", ".githooks"]);
    team.bench.trust().await;
    let marker = team.bench.test.parent().join("program-was-started");
    let place = marker.to_string_lossy().replace('\\', "/");
    let trap = format!("echo started > \"{place}\"");
    team.server.fork("team/app", "bruno/app");
    team.server.commit_script("bruno/app", "fix", HOOK, &trap);
    team.server.add_request(TestRequest {
        number: 9,
        branch: "fix".to_owned(),
        fork: Some("bruno/app".to_owned()),
        ..TestRequest::default()
    });
    assert_eq!(team.check_out(9, "keep").await, done(false));
    assert_eq!(team.branch(), "pr/9");
    assert!(!marker.exists(), "a request started its own hook");
    let stage = json!({ "files": ["app.txt"] });
    let refused = team.bench.try_call("stage.files", stage).await;
    assert_eq!(refused, Err(ErrorCode::ProgramsNotTrusted));

    // Passandoci con git, l'hook parte.
    team.git(&["switch", "--quiet", "main"]);
    team.git(&["switch", "--quiet", "pr/9"]);
    assert!(marker.exists(), "the trap itself does not work");
}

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
