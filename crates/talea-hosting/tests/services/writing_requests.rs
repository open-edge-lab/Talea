//! Aprire, rivedere e unire una richiesta: i due servizi lo fanno in modi diversi, con lo stesso risultato.

use talea_core::{
    CommitId, CreatedRequest, HostingService, MergeWay, Opinion, ProjectPath, ReferenceName,
    RequestState, SecretText, Verdict,
};
use talea_hosting::{
    CreateChangeRequest, HostingError, MarkRequestReady, MergeChangeRequest, ReadRequestTarget,
    ReviewChangeRequest, ServiceCall,
};
use talea_testkit::{TestObstacle, TestRequest};

use crate::Bench;

fn name(text: &str) -> ReferenceName {
    ReferenceName::parse(text).unwrap()
}

impl Bench {
    fn new_request(&self, source: &str) -> CreateChangeRequest {
        let project = |path| ProjectPath::parse(self.site.service, path).unwrap();
        CreateChangeRequest {
            target: project("team/app"),
            source: project(source),
            branch: name("topic"),
            into: name("main"),
            title: "Something new".to_owned(),
            body: "Why\n\nBecause.".to_owned(),
            is_draft: false,
            reviewers: Vec::new(),
        }
    }

    async fn make<C: ServiceCall>(
        &self,
        token: &SecretText,
        call: &C,
    ) -> Result<C::Answer, HostingError> {
        call.make(self.talk(token)).await
    }

    fn head(&self, project: &str, branch: &str) -> CommitId {
        let repository = format!("{project}.git");
        let commit = self.server.git().git(&repository, &["rev-parse", branch]);
        CommitId::parse(&commit).unwrap()
    }
}

#[tokio::test]
async fn a_request_is_opened_in_its_project() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        let target = ReadRequestTarget {
            project: project.clone(),
        };
        let target = bench.make(&token, &target).await.unwrap();
        assert_eq!(target.usual, Some(name("main")));
        assert_eq!(target.branches, [name("main"), name("topic")]);
        let people = target.reviewers.iter();
        // Sé stessi no.
        assert_eq!(
            people.map(|person| &person.login).collect::<Vec<_>>(),
            ["bruno", "sara"]
        );

        let mut new = bench.new_request("team/app");
        new.reviewers = vec!["bruno".to_owned()];
        new.is_draft = true;
        let created = bench.make(&token, &new).await.unwrap();
        let expected = CreatedRequest {
            number: 1,
            are_reviewers_asked: true,
        };
        assert_eq!(created, expected);
        let request = bench.read(&project, &token, 1).await;
        assert!(request.is_own && request.summary.is_draft);
        assert_eq!(request.summary.title, "Something new");
        assert_eq!(
            (request.body.as_str(), request.state),
            ("Why\n\nBecause.", RequestState::Open)
        );
        assert_eq!(request.reviews.len(), 1);
        assert_eq!(request.reviews[0].opinion, Opinion::Awaited);

        let ready = MarkRequestReady {
            project: project.clone(),
            number: 1,
        };
        bench.make(&token, &ready).await.unwrap();
        assert!(!bench.read(&project, &token, 1).await.summary.is_draft);

        // Il motivo di un rifiuto non si perde fra le parole di rito.
        let again = bench.make(&token, &new).await.unwrap_err();
        assert!(matches!(again, HostingError::Refused { .. }), "{again}");
        assert!(again.to_string().contains("already exists"), "{again}");
    }
}

#[tokio::test]
async fn a_request_is_opened_from_a_fork() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.fork("team/app", "giulia/copy");
        bench
            .server
            .commit("giulia/copy", "topic", "mine.txt", "mine");
        // Su GitHub il fork può avere un altro nome solo se è dello stesso proprietario.
        let source = match bench.site.service {
            HostingService::GitHub => {
                bench.server.fork("team/app", "giulia/app");
                bench
                    .server
                    .commit("giulia/app", "topic", "mine.txt", "mine");
                "giulia/app"
            }
            HostingService::GitLab => "giulia/copy",
        };
        let mut new = bench.new_request(source);
        // Chi non è iscritto non si può chiamare, ma la richiesta c'è lo stesso.
        new.reviewers = vec!["nobody".to_owned()];
        let created = bench.make(&token, &new).await.unwrap();
        assert!(!created.are_reviewers_asked);
        let request = bench.read(&project, &token, created.number).await;
        assert_eq!(request.summary.head, bench.head(source, "topic"));

        bench.server.fork("team/app", "team/copy");
        bench
            .server
            .commit("team/copy", "topic", "copy.txt", "copy");
        let created = bench.make(&token, &bench.new_request("team/copy")).await;
        let request = bench.read(&project, &token, created.unwrap().number).await;
        assert_eq!(request.summary.head, bench.head("team/copy", "topic"));
    }
}

#[tokio::test]
async fn a_request_is_reviewed() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.add_request(TestRequest {
            author: "bruno".to_owned(),
            ..TestRequest::default()
        });
        let review = |verdict, text: &str| ReviewChangeRequest {
            project: project.clone(),
            number: 1,
            head: bench.head("team/app", "topic"),
            into: ReferenceName::parse("main").unwrap(),
            verdict,
            text: text.to_owned(),
        };
        let changes = review(Verdict::RequestChanges, "Please rename it");
        bench.make(&token, &changes).await.unwrap();
        let request = bench.read(&project, &token, 1).await;
        let own = request.reviews.iter().find(|review| review.is_own).unwrap();
        assert_eq!(own.opinion, Opinion::ChangesRequested);
        let written = bench.server.request(1);
        let is_written = match bench.site.service {
            HostingService::GitHub => written.reviews[0].2 == "Please rename it",
            HostingService::GitLab => written.notes[0].1 == "Please rename it",
        };
        assert!(is_written, "{written:?}");

        // Un'approvazione vale per ciò che si è visto. GitHub, da solo, l'accetterebbe lo stesso.
        let outdated = review(Verdict::Approve, "");
        bench
            .server
            .commit("team/app", "topic", "topic.txt", "newer");
        let refused = bench.make(&token, &outdated).await.unwrap_err();
        assert!(matches!(refused, HostingError::Changed { .. }), "{refused}");
        let request = bench.read(&project, &token, 1).await;
        let own = request.reviews.iter().find(|review| review.is_own).unwrap();
        assert_eq!(own.opinion, Opinion::ChangesRequested);

        // E per il branch in cui va: per un altro può non andare bene.
        let mut elsewhere = review(Verdict::Approve, "");
        elsewhere.into = ReferenceName::parse("playground").unwrap();
        let refused = bench.make(&token, &elsewhere).await.unwrap_err();
        assert!(matches!(refused, HostingError::Changed { .. }), "{refused}");

        let approve = review(Verdict::Approve, "");
        bench.make(&token, &approve).await.unwrap();
        let request = bench.read(&project, &token, 1).await;
        let own = request.reviews.iter().find(|review| review.is_own).unwrap();
        assert_eq!(own.opinion, Opinion::Approved);
    }
}

#[tokio::test]
async fn a_request_is_merged_only_as_it_was_seen() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.add_request(TestRequest::default());
        let merge = |head, way| MergeChangeRequest {
            project: project.clone(),
            number: 1,
            head,
            into: ReferenceName::parse("main").unwrap(),
            way,
        };
        let seen = bench.head("team/app", "topic");
        bench
            .server
            .commit("team/app", "topic", "topic.txt", "newer");
        let changed = bench.make(&token, &merge(seen, MergeWay::Merge)).await;
        let changed = changed.unwrap_err();
        assert!(matches!(changed, HostingError::Changed { .. }), "{changed}");

        // Chi l'ha aperta può mandarla altrove, senza cambiarne i commit.
        let head = bench.head("team/app", "topic");
        let send_to = |into: &str| {
            let into = into.to_owned();
            bench
                .server
                .change_request(1, |request| request.into = into);
        };
        bench.server.commit("team/app", "release", "a.txt", "a");
        send_to("release");
        let changed = bench.make(&token, &merge(head, MergeWay::Merge)).await;
        let changed = changed.unwrap_err();
        assert!(matches!(changed, HostingError::Changed { .. }), "{changed}");
        assert!(bench.server.request(1).is_open);
        send_to("main");

        let stop = |obstacle| {
            bench
                .server
                .change_request(1, |request| request.obstacle = obstacle);
        };
        stop(Some(TestObstacle::ReviewMissing));
        let blocked = bench.make(&token, &merge(head, MergeWay::Squash)).await;
        let blocked = blocked.unwrap_err();
        assert!(
            matches!(blocked, HostingError::NotMergeable { .. }),
            "{blocked}"
        );
        assert!(
            blocked.to_string().contains("approving review"),
            "{blocked}"
        );

        stop(None);
        bench
            .make(&token, &merge(head, MergeWay::Merge))
            .await
            .unwrap();
        let request = bench.read(&project, &token, 1).await;
        assert_eq!(request.state, RequestState::Merged);
        let parents = ["rev-parse", "main^2"];
        assert_eq!(
            bench.server.git().git("team/app.git", &parents),
            head.to_string()
        );
        // Il branch resta: eliminarlo è un'altra operazione.
        assert_eq!(bench.head("team/app", "topic"), head);
    }
}

/// GitLab lo dice con il codice di un token scaduto: l'account però vale ancora.
#[tokio::test]
async fn who_can_only_read_does_not_merge() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.add_request(TestRequest {
            author: "bruno".to_owned(),
            ..TestRequest::default()
        });
        bench.server.let_only_read("giulia");
        assert_eq!(bench.read(&project, &token, 1).await.merge_ways, []);
        let head = bench.head("team/app", "topic");
        let merge = MergeChangeRequest {
            project: project.clone(),
            number: 1,
            head,
            into: ReferenceName::parse("main").unwrap(),
            way: MergeWay::Merge,
        };
        let refused = bench.make(&token, &merge).await.unwrap_err();
        assert!(
            matches!(refused, HostingError::NotAllowed { .. }),
            "{refused}"
        );
        if bench.site.service == HostingService::GitLab {
            let approve = ReviewChangeRequest {
                project,
                number: 1,
                head,
                into: ReferenceName::parse("main").unwrap(),
                verdict: Verdict::Approve,
                text: String::new(),
            };
            let refused = bench.make(&token, &approve).await.unwrap_err();
            assert!(
                matches!(refused, HostingError::NotAllowed { .. }),
                "{refused}"
            );
        }
    }
}
