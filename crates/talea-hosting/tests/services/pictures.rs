//! Le immagini delle persone: chi ha scritto dei commit, e da dove si scaricano.

use std::time::Duration;

use talea_core::{CommitId, CommitPicture, PictureKind};
use talea_hosting::{HostingError, HttpClient, ReadAuthors, ServiceCall, download_picture};
use talea_testkit::HostingMischief;

use crate::Bench;

#[tokio::test]
async fn who_wrote_a_commit_is_known_by_the_service() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        bench.server.add_picture("bruno");
        let commit = |branch: &str| {
            let arguments = ["rev-parse", branch];
            let found = bench.server.git().git("team/app.git", &arguments);
            CommitId::parse(&found).unwrap()
        };
        let elsewhere = CommitId::parse(&"1".repeat(40)).unwrap();
        let reading = ReadAuthors {
            project,
            commits: vec![commit("main"), elsewhere, commit("topic")],
        };
        let found = reading.make(bench.talk(&token)).await.unwrap();
        let [first, second] = found.as_slice() else {
            panic!("the service knows two of them: {found:?}");
        };
        assert_eq!(
            (first.commit, second.commit),
            (commit("main"), commit("topic"))
        );
        let id = first.picture.clone().unwrap();
        assert_eq!(second.picture.as_ref(), Some(&id));

        let address = bench.pictures.address_of(&id).unwrap();
        let picture = download_picture(&bench.http, address).await.unwrap();
        assert_eq!(picture.kind, PictureKind::Png);
    }
}

/// Chi non ha un account sul servizio, o non ha un'immagine, resta con le iniziali.
#[tokio::test]
async fn somebody_has_no_picture() {
    for bench in Bench::both() {
        let (project, token) = bench.with_project();
        let main = bench
            .server
            .git()
            .git("team/app.git", &["rev-parse", "main"]);
        let commit = CommitId::parse(&main).unwrap();
        let commits = vec![commit];
        let reading = ReadAuthors { project, commits };
        let found = reading.make(bench.talk(&token)).await.unwrap();
        let picture = None;
        assert_eq!(found, [CommitPicture { commit, picture }]);
    }
}

#[tokio::test]
async fn only_a_small_picture_is_accepted() {
    for bench in Bench::both() {
        let address = || format!("{}/pictures/bruno.png", bench.server.address());
        let evil = Bench::both().into_iter().next().unwrap();
        for mischief in [
            HostingMischief::SendsAPage,
            HostingMischief::SendsTooMuch(3 * 1024 * 1024),
            HostingMischief::FallsHalfWay,
            HostingMischief::Refuses(404, "not here".to_owned()),
            HostingMischief::RedirectsTo(format!("{}/pictures/bruno.png", evil.server.address())),
        ] {
            bench.server.misbehave(mischief.clone());
            let refused = download_picture(&bench.http, address()).await;
            assert!(refused.is_err(), "{mischief:?}");
        }
        assert_eq!(evil.server.requests(), Vec::<String>::new());
        bench.server.misbehave(HostingMischief::Hangs);
        let http = HttpClient::new().unwrap();
        let hasty = http.waiting_at_most(Duration::from_millis(200));
        let late = download_picture(&hasty, address()).await.unwrap_err();
        assert!(matches!(late, HostingError::TimedOut { .. }), "{late}");
    }
}
