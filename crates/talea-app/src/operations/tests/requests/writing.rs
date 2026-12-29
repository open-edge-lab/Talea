//! Aprire, rivedere e unire una richiesta partendo da un repository.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{HostingKind, TestObstacle, TestRequest};

use super::super::hosted::Team;

impl Team {
    async fn try_call(&self, operation: &str, input: Value) -> Result<Value, ErrorCode> {
        self.bench.call_general(operation, input).await
    }

    /// Giulia ha lavorato in un branch, e lo ha pubblicato.
    fn publish(&self, branch: &str, subjects: &[&str]) {
        self.git(&["switch", "--quiet", "--create", branch, "origin/main"]);
        for subject in subjects {
            self.bench.test.write("mine.txt", subject);
            self.bench.test.commit(subject);
        }
        self.server
            .git()
            .git("team/app.git", &["config", "http.receivepack", "true"]);
        let folder = self.server.git().repository("team/app.git");
        let folder = folder.to_str().unwrap();
        self.git(&["push", "--quiet", folder, branch]);
    }

    fn new_request(&self, branch: &str) -> Value {
        json!({
            "place": self.place("team/app"),
            "remote": "origin",
            "branch": branch,
            "into": "main",
            "title": " Mine ",
            "body": "Because.",
            "isDraft": false,
            "reviewers": [],
        })
    }
}

#[tokio::test]
async fn a_request_is_proposed_from_its_commits() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    let target = json!({ "place": team.place("team/app") });
    let target = team.try_call("change_request.read_target", target).await;
    let target = target.unwrap();
    assert_eq!(
        (&target["usual"], &target["branches"]),
        (&json!("main"), &json!(["main", "topic"]))
    );
    assert_eq!(target["reviewers"][0]["login"], "bruno");

    team.publish("one", &["Only one\n\nWith a reason."]);
    let propose = |branch: &str| {
        let place = team.place("team/app");
        json!({ "place": place, "branch": branch, "into": "main" })
    };
    let proposed = team
        .bench
        .call("change_request.propose", propose("one"))
        .await;
    let expected = json!({ "title": "Only one", "body": "With a reason.", "commits": 1 });
    assert_eq!(proposed, expected);

    team.publish("three", &["First", "Second", "Third"]);
    let proposed = team
        .bench
        .call("change_request.propose", propose("three"))
        .await;
    let expected = json!({ "title": "Third", "body": "- First\n- Second\n- Third", "commits": 3 });
    assert_eq!(proposed, expected);

    let mut unknown = propose("three");
    unknown["into"] = json!("elsewhere");
    let proposed = team.bench.call("change_request.propose", unknown).await;
    assert_eq!(
        (&proposed["title"], &proposed["commits"]),
        (&json!("Third"), &Value::Null)
    );
}

#[tokio::test]
async fn a_request_goes_from_opened_to_merged() {
    for kind in [HostingKind::GitHub, HostingKind::GitLab] {
        let team = Team::new(kind).await;
        team.connect().await;
        team.publish("mine", &["Mine"]);
        let mut new = team.new_request("mine");
        new["isDraft"] = json!(true);
        new["reviewers"] = json!(["bruno"]);
        let created = team.bench.call("change_request.create", new).await;
        assert_eq!(created, json!({ "number": 1, "areReviewersAsked": true }));
        let read = team.read("team/app", 1).await;
        assert_eq!(
            (&read["request"]["summary"]["title"], &read["localBranch"]),
            (&json!("Mine"), &json!("mine"))
        );
        assert_eq!(read["request"]["obstacle"], "draft");

        let request = json!({ "place": team.place("team/app"), "number": 1 });
        let ready = team
            .try_call("change_request.mark_ready", request.clone())
            .await;
        assert_eq!(ready, Ok(Value::Null));
        assert_eq!(
            team.read("team/app", 1).await["request"]["obstacle"],
            Value::Null
        );

        let mut merge = request;
        merge["head"] = json!(team.tip());
        merge["into"] = json!("main");
        merge["way"] = json!("squash");
        let before = team.git(&["for-each-ref"]);
        let merged = team.try_call("change_request.merge", merge).await;
        assert_eq!(merged, Ok(Value::Null));
        // Qui non è cambiato nulla, e il branch c'è ancora anche nel progetto.
        assert_eq!(team.git(&["for-each-ref"]), before);
        assert_eq!(
            team.server
                .git()
                .git("team/app.git", &["rev-parse", "mine"]),
            team.tip()
        );
        assert_eq!(team.read("team/app", 1).await["request"]["state"], "merged");
        assert_eq!(team.list().await["total"], 0);
    }
}

#[tokio::test]
async fn what_the_user_did_not_see_is_not_merged() {
    for kind in [HostingKind::GitHub, HostingKind::GitLab] {
        let team = Team::new(kind).await;
        team.connect().await;
        team.server.add_request(TestRequest::default());
        let read = team.read("team/app", 1).await;
        let merge = json!({
            "place": team.place("team/app"),
            "number": 1,
            "head": read["request"]["summary"]["head"],
            "into": "main",
            "way": "squash",
        });
        team.server
            .commit("team/app", "topic", "topic.txt", "newer\n");
        let changed = team.try_call("change_request.merge", merge.clone()).await;
        assert_eq!(changed, Err(ErrorCode::ChangeRequestChanged));
        assert!(team.server.request(1).is_open);

        let read = team.read("team/app", 1).await;
        let mut merge = merge;
        merge["head"] = read["request"]["summary"]["head"].clone();
        team.server.change_request(1, |request| {
            request.obstacle = Some(TestObstacle::ReviewMissing);
        });
        let blocked = team.try_call("change_request.merge", merge).await;
        assert_eq!(blocked, Err(ErrorCode::ChangeRequestNotMergeable));
        // L'account vale ancora.
        let accounts = team.try_call("account.list", json!({})).await.unwrap();
        assert_eq!(accounts[0]["state"], "valid");
    }
}

#[tokio::test]
async fn a_review_needs_words_unless_it_approves() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    team.server.add_request(TestRequest {
        author: "bruno".to_owned(),
        ..TestRequest::default()
    });
    let head = team.read("team/app", 1).await["request"]["summary"]["head"].clone();
    let review = |verdict: &str, text: &str| {
        let place = team.place("team/app");
        let review = json!({
            "place": place, "number": 1, "head": head, "into": "main",
            "verdict": verdict, "text": text,
        });
        team.try_call("change_request.review", review)
    };
    let silent = review("request_changes", " \n").await;
    assert_eq!(silent, Err(ErrorCode::OperationInputInvalid));
    assert_eq!(team.server.request(1).reviews, []);
    review("request_changes", " Rename it ").await.unwrap();
    assert_eq!(team.server.request(1).reviews[0].2, "Rename it");
    review("approve", "").await.unwrap();
    let read = team.read("team/app", 1).await;
    assert_eq!(read["request"]["reviews"][0]["opinion"], "approved");
    assert_eq!(read["request"]["reviews"][0]["isOwn"], true);
}

#[tokio::test]
async fn a_request_can_only_come_from_the_same_service() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    team.git(&["remote", "add", "elsewhere", "https://example.com/team/app"]);
    let mut new = team.new_request("topic");
    new["remote"] = json!("elsewhere");
    let refused = team.bench.try_call("change_request.create", new).await;
    assert_eq!(refused, Err(ErrorCode::ProjectNotFound));
    let mut new = team.new_request("topic");
    new["title"] = json!("  ");
    let refused = team.bench.try_call("change_request.create", new).await;
    assert_eq!(refused, Err(ErrorCode::OperationInputInvalid));
    // Il motivo del servizio arriva all'utente, fra i dettagli.
    let missing = team.new_request("never-sent");
    let refused = team.bench.try_call("change_request.create", missing).await;
    assert_eq!(refused, Err(ErrorCode::ServiceRefused));
}
