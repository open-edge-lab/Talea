//! Le richieste di unione, per come le raccontano i due servizi.

use talea_core::{
    ChangeRequest, ChangeRequestList, CheckState, ChecksState, HostingService, MergeObstacle,
    MergeWay, Opinion, ProjectPath, RequestSource, Reviewer, SecretText,
};
use talea_hosting::{HostingError, ListChangeRequests, ReadChangeRequest, ServiceCall};
use talea_testkit::{TestCheck, TestObstacle, TestOpinion, TestRequest};

use crate::Bench;

impl Bench {
    /// Un progetto con un branch da unire, visto da Giulia.
    pub fn with_project(&self) -> (ProjectPath, SecretText) {
        self.server.add_person("bruno", "Bruno Conti");
        self.server.add_person("sara", "");
        self.server.add_project("team/app", true);
        self.server.commit("team/app", "main", "app.txt", "first");
        self.server
            .commit("team/app", "topic", "topic.txt", "topic");
        let project = ProjectPath::parse(self.site.service, "team/app").unwrap();
        let token = SecretText::new(self.server.give_personal_token("giulia"));
        (project, token)
    }

    async fn list(&self, project: &ProjectPath, token: &SecretText) -> ChangeRequestList {
        let project = project.clone();
        let listing = ListChangeRequests { project };
        listing.make(self.talk(token)).await.unwrap()
    }

    pub async fn read(
        &self,
        project: &ProjectPath,
        token: &SecretText,
        number: u32,
    ) -> ChangeRequest {
        let project = project.clone();
        let reading = ReadChangeRequest { project, number };
        reading.make(self.talk(token)).await.unwrap()
    }
}

#[tokio::test]
async fn the_open_requests_are_listed() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        assert_eq!(bench.list(&project, &token).await.requests, []);
        bench.server.add_request(TestRequest {
            number: 3,
            title: "Fix <b>it</b>".to_owned(),
            author: "bruno".to_owned(),
            asked: vec!["giulia".to_owned()],
            checks: vec![
                ("build".to_owned(), TestCheck::Passed),
                ("lint".to_owned(), TestCheck::Failed),
            ],
            ..TestRequest::default()
        });
        bench.server.add_request(TestRequest {
            number: 4,
            is_draft: true,
            ..TestRequest::default()
        });
        bench.server.add_request(TestRequest {
            number: 5,
            is_open: false,
            ..TestRequest::default()
        });
        let list = bench.list(&project, &token).await;
        assert_eq!(list.total, 2);
        let [draft, fix] = list.requests.as_slice() else {
            panic!("two requests: {list:?}");
        };
        assert!(draft.is_draft && draft.checks == ChecksState::None);
        assert_eq!((draft.number, draft.title.as_str()), (4, "Something new"));
        assert!(!draft.is_waiting_for_me && fix.is_waiting_for_me);
        assert_eq!((fix.number, fix.title.as_str()), (3, "Fix <b>it</b>"));
        assert_eq!(fix.checks, ChecksState::Failed);
        assert_eq!(fix.author.as_ref().unwrap().login, "bruno");
        assert_eq!(fix.source, RequestSource::SameProject);
        assert_eq!((fix.branch.as_str(), fix.into.as_str()), ("topic", "main"));
        let tip = bench
            .server
            .git()
            .git("team/app.git", &["rev-parse", "topic"]);
        assert_eq!(fix.head.to_string(), tip);
        assert_eq!(fix.created_at, Some(1_798_534_800));
    }
}

#[tokio::test]
async fn a_request_is_read_with_its_checks_and_reviews() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.add_request(TestRequest {
            body: "Why\n\nBecause.".to_owned(),
            checks: vec![
                ("build".to_owned(), TestCheck::Passed),
                ("test".to_owned(), TestCheck::Running),
                ("docs".to_owned(), TestCheck::Skipped),
            ],
            reviews: vec![(
                "bruno".to_owned(),
                TestOpinion::ChangesRequested,
                "Please rename it".to_owned(),
            )],
            asked: vec!["sara".to_owned()],
            comments: 2,
            ..TestRequest::default()
        });
        let request = bench.read(&project, &token, 1).await;
        assert!(request.is_own && request.deletes_branch);
        assert_eq!(
            (request.body.as_str(), request.comments),
            ("Why\n\nBecause.", 2)
        );
        let checks = request.checks.iter();
        let checks: Vec<_> = checks
            .map(|check| (check.name.as_str(), check.state, check.seconds.is_some()))
            .collect();
        assert_eq!(checks[0], ("build", CheckState::Passed, true));
        assert_eq!(checks[1], ("test", CheckState::Running, false));
        assert_eq!(checks[2].1, CheckState::Skipped);
        assert_eq!(request.checks[0].seconds, Some(90));
        let opinions = request.reviews.iter().map(|review| {
            let Reviewer::Person { person } = &review.reviewer else {
                panic!("a person");
            };
            (person.login.clone(), review.opinion)
        });
        let mut opinions: Vec<_> = opinions.collect();
        opinions.sort_by(|one, other| one.0.cmp(&other.0));
        assert_eq!(
            opinions,
            [
                ("bruno".to_owned(), Opinion::ChangesRequested),
                ("sara".to_owned(), Opinion::Awaited),
            ]
        );
        let usual = match bench.site.service {
            HostingService::GitHub => [MergeWay::Squash, MergeWay::Merge],
            HostingService::GitLab => [MergeWay::Squash, MergeWay::Usual],
        };
        assert_eq!(request.merge_ways, usual);
        assert_eq!(request.obstacle, None);
    }
}

#[tokio::test]
async fn what_prevents_a_merge_is_explained() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.add_request(TestRequest::default());
        for (obstacle, expected) in [
            (TestObstacle::Conflicts, MergeObstacle::Conflicts),
            (TestObstacle::ReviewMissing, MergeObstacle::ReviewMissing),
            (TestObstacle::Outdated, MergeObstacle::Outdated),
        ] {
            bench
                .server
                .change_request(1, |request| request.obstacle = Some(obstacle));
            let request = bench.read(&project, &token, 1).await;
            assert_eq!(request.obstacle, Some(expected));
        }
        bench
            .server
            .change_request(1, |request| request.is_draft = true);
        let request = bench.read(&project, &token, 1).await;
        assert_eq!(request.obstacle, Some(MergeObstacle::Draft));
    }
}

/// Chi l'ha aperta può non avere più un account, e la sua copia del progetto può essere sparita.
#[tokio::test]
async fn a_request_outlives_its_author() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.add_project("bruno/app", false);
        bench.server.commit("bruno/app", "fix", "fix.txt", "fix");
        let request = |number, author: &str, fork: &str| TestRequest {
            number,
            author: author.to_owned(),
            branch: "fix".to_owned(),
            fork: Some(fork.to_owned()),
            ..TestRequest::default()
        };
        bench.server.add_request(request(1, "bruno", "bruno/app"));
        let list = bench.list(&project, &token).await;
        let fork = ProjectPath::parse(bench.site.service, "bruno/app").unwrap();
        assert_eq!(
            list.requests[0].source,
            RequestSource::Fork { project: fork }
        );
        bench.server.change_request(1, |request| {
            "gone".clone_into(&mut request.author);
        });
        bench.server.remove_project("bruno/app");
        let list = bench.list(&project, &token).await;
        assert_eq!(list.requests[0].author, None);
        assert_eq!(list.requests[0].source, RequestSource::Unknown);
    }
}

#[tokio::test]
async fn what_is_not_there_is_not_found() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        let number = 9;
        let missing = ReadChangeRequest { project, number };
        let error = missing.make(bench.talk(&token)).await.unwrap_err();
        assert!(matches!(error, HostingError::NotFound { .. }), "{error}");
        let project = ProjectPath::parse(bench.site.service, "team/other").unwrap();
        let missing = ListChangeRequests { project };
        let error = missing.make(bench.talk(&token)).await.unwrap_err();
        assert!(matches!(error, HostingError::NotFound { .. }), "{error}");
    }
}
