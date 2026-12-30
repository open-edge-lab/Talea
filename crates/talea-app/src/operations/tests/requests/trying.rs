//! Provare una richiesta: Talea passa al suo branch, e ciò che ha fatto l'utente resta dov'è.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::{HostingKind, TestRequest};

use super::super::bench::{blocked, done};
use super::super::hosted::Team;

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

    // Annullando torna indietro anche il branch, che era rimasto a prima.
    let before = team.git(&["rev-parse", "topic~1"]);
    team.bench.call("undo.last", json!({})).await;
    assert_eq!(team.branch(), "main");
    assert_eq!(team.git(&["rev-parse", "topic"]), before);
    assert_eq!(team.check_out(1, "keep").await, done(false));

    // Con sopra dei commit dell'utente contiene comunque la richiesta.
    team.bench.test.write("mine.txt", "mine\n");
    team.bench.test.commit("Mine");
    let mine = team.tip();
    team.git(&["switch", "--quiet", "main"]);
    assert_eq!(team.check_out(1, "keep").await, done(false));
    assert_eq!(
        (team.branch(), team.tip()),
        ("topic".to_owned(), mine.clone())
    );

    // Se il collega va avanti la si prova altrove: quelli dell'utente restano dove sono.
    let further = team
        .server
        .commit("team/app", "topic", "topic.txt", "further\n");
    assert_eq!(team.check_out(1, "keep").await, done(false));
    assert_eq!((team.branch(), team.tip()), ("pr/1".to_owned(), further));
    assert_eq!(team.git(&["rev-parse", "topic"]), mine);
}

/// Si prova ciò che si è visto: se intanto è arrivato altro prima va guardato.
#[tokio::test]
async fn commits_nobody_has_seen_are_not_tried() {
    let team = Team::new(HostingKind::GitLab).await;
    team.connect().await;
    team.server.add_request(TestRequest::default());
    let seen = team.read("team/app", 1).await["request"]["summary"]["head"].clone();
    team.server
        .commit("team/app", "topic", "topic.txt", "newer\n");
    let refused = team.check_out_at(1, &seen, "keep").await;
    assert_eq!(refused, Err(ErrorCode::ChangeRequestChanged));
    assert_eq!(team.branch(), "main");
    assert_eq!(team.git(&["branch", "--list", "topic"]), "");
}

/// Chi l'ha aperta può riscriverla, e un altro progetto può averne una con lo stesso numero: il branch di allora non
/// basta a provarla.
#[tokio::test]
async fn a_rewritten_request_is_tried_somewhere_else() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    let first = team.propose_from_fork(7);
    assert_eq!(team.check_out(7, "keep").await, done(false));
    let rewritten = {
        let parent = team
            .server
            .git()
            .git("bruno/app.git", &["rev-parse", "fix~1"]);
        let set = ["update-ref", "refs/heads/fix", &parent];
        team.server.git().git("bruno/app.git", &set);
        team.server
            .commit("bruno/app", "fix", "fix.txt", "from the beginning\n")
    };
    for expected in ["done", "unchanged"] {
        let outcome = team.check_out(7, "keep").await;
        assert_eq!(outcome["kind"], expected);
        let place = (team.branch(), team.tip());
        assert_eq!(place, ("pr/7-2".to_owned(), rewritten.clone()));
    }
    assert_eq!(team.git(&["rev-parse", "pr/7"]), first);
}

/// Il branch in cui la si prova può avere altro: commit dell'utente, o quelli che chi l'ha aperta ha tolto.
#[tokio::test]
async fn the_other_commits_of_a_tried_branch_are_counted() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    let head = json!(team.propose_from_fork(7));
    let tried = team.check_out_at(7, &head, "keep").await.unwrap();
    assert_eq!(tried["otherCommits"], 0);
    team.bench.test.write("mine.txt", "mine\n");
    team.bench.test.commit("Mine");
    let tried = team.check_out_at(7, &head, "keep").await.unwrap();
    assert_eq!(tried["outcome"]["kind"], "unchanged");
    assert_eq!(tried["otherCommits"], 1);
}

/// Un file cambiato qui, che solo i commit nuovi toccano: o si passa al branch aggiornato, o non cambia nulla.
#[tokio::test]
async fn a_branch_that_cannot_be_reached_stays_where_it_was() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    team.server.add_request(TestRequest::default());
    assert_eq!(team.check_out(1, "keep").await, done(false));
    let before = team.tip();
    team.git(&["switch", "--quiet", "main"]);
    let newest = team
        .server
        .commit("team/app", "topic", "app.txt", "theirs\n");
    team.bench.test.write("app.txt", "mine\n");
    assert_eq!(team.check_out(1, "keep").await, blocked(&["app.txt"]));
    assert_eq!(team.branch(), "main");
    assert_eq!(team.git(&["rev-parse", "topic"]), before);
    assert_eq!(team.check_out(1, "put_aside").await, done(true));
    assert_eq!((team.branch(), team.tip()), ("topic".to_owned(), newest));
}

/// Uno sconosciuto può chiamare il suo branch come vuole. `Main` su Windows è lo stesso file di `main`. Dal terminale
/// `origin/main` prenderebbe il posto di quello vero, `1a2b3c4` quello di un commit, `v1.0` quello di un tag. E finché
/// c'è `main.LOCK` git crede che qualcuno stia cambiando `main`.
#[tokio::test]
async fn a_name_chosen_to_confuse_is_not_used() {
    let mut names = vec!["origin/main", "1a2b3c4", "heads/main", "v1.0"];
    if cfg!(any(windows, target_os = "macos")) {
        names.extend(["Main", "main.LOCK"]);
    }
    // Da solo non può stare insieme al primo.
    for names in [names, vec!["origin"]] {
        let team = Team::new(HostingKind::GitHub).await;
        team.connect().await;
        team.git(&["tag", "v1.0"]);
        let known = || team.git(&["rev-parse", "main", "refs/remotes/origin/main"]);
        let before = known();
        for (number, name) in (1..).zip(names) {
            let place = format!("strange-{number}");
            let commit = team
                .server
                .commit("team/app", &place, "strange.txt", "strange\n");
            team.server.git().add_packed("team/app.git", name, &commit);
            team.server.add_request(TestRequest {
                number,
                branch: name.to_owned(),
                ..TestRequest::default()
            });
            assert_eq!(team.check_out(number, "keep").await, done(false));
            let place = (team.branch(), team.tip());
            assert_eq!(place, (format!("pr/{number}"), commit), "{name}");
            assert_eq!(known(), before, "{name}");
        }
        team.git(&["switch", "--quiet", "main"]);
        team.bench.test.write("mine.txt", "mine\n");
        team.bench.test.commit("Mine");
    }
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
