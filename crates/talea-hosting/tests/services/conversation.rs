//! Servizi che si comportano male, e account che non vanno bene.

use std::time::Duration;

use talea_core::SecretText;
use talea_hosting::{HostingError, ReadViewer, ServiceCall};
use talea_testkit::{HostingKind, HostingMischief, HostingServer};

use crate::Bench;

impl Bench {
    async fn failure(&self, mischief: HostingMischief) -> HostingError {
        let token = SecretText::new(self.server.give_personal_token("giulia"));
        self.server.misbehave(mischief);
        let answer = ReadViewer.make(self.talk(&token)).await;
        self.server.misbehave(HostingMischief::None);
        answer.unwrap_err()
    }
}

#[tokio::test]
async fn a_personal_token_is_enough() {
    for bench in Bench::both() {
        let token = SecretText::new(bench.server.give_personal_token("giulia"));
        let person = ReadViewer.make(bench.talk(&token)).await.unwrap();
        assert_eq!(person.login, "giulia");
        assert_eq!(
            bench.server.requests(),
            vec!["POST /api/graphql Viewer".to_owned()]
        );
    }
}

#[tokio::test]
async fn an_unknown_account_is_told_apart_from_a_broken_service() {
    for bench in Bench::both() {
        for token in ["never given", "with\nnew lines"] {
            let token = SecretText::new(token);
            let error = ReadViewer.make(bench.talk(&token)).await.unwrap_err();
            assert!(
                matches!(error, HostingError::AccountNotAccepted { .. }),
                "{error}"
            );
        }
        let refuse = |code, text: &str| HostingMischief::Refuses(code, text.to_owned());
        let error = bench.failure(refuse(500, "")).await;
        assert!(
            matches!(error, HostingError::InvalidAnswer { .. }),
            "{error}"
        );
        let error = bench.failure(refuse(429, "")).await;
        assert!(matches!(error, HostingError::TooManyRequests), "{error}");
        let message = r#"{"message": "Resource not accessible"}"#;
        let error = bench.failure(refuse(403, message)).await;
        assert!(
            matches!(&error, HostingError::NotAllowed { reason } if reason == "Resource not accessible"),
            "{error}"
        );
        let message = r#"{"message": "Although you appear to have the correct authorization credentials, the `team` organization has enabled OAuth App access restrictions, meaning that data access to third-parties is limited."}"#;
        let error = bench.failure(refuse(403, message)).await;
        assert!(
            matches!(error, HostingError::OrganizationNotApproved { .. }),
            "{error}"
        );
    }
}

#[tokio::test]
async fn an_answer_that_never_ends_is_left_there() {
    for mut bench in Bench::both() {
        let error = bench.failure(HostingMischief::SendsTooMuch(20 << 20)).await;
        assert!(
            matches!(error, HostingError::InvalidAnswer { .. }),
            "{error}"
        );
        let error = bench.failure(HostingMischief::FallsHalfWay).await;
        assert!(matches!(error, HostingError::Unreachable { .. }), "{error}");
        let error = bench.failure(HostingMischief::SendsAPage).await;
        assert!(
            matches!(error, HostingError::InvalidAnswer { .. }),
            "{error}"
        );
        bench.http = bench.http.waiting_at_most(Duration::from_millis(200));
        let error = bench.failure(HostingMischief::Hangs).await;
        assert!(matches!(error, HostingError::TimedOut { .. }), "{error}");
    }
}

/// Chi risponde non deve poter mandare il token dell'utente da un'altra parte.
#[tokio::test]
async fn nobody_sends_the_account_somewhere_else() {
    for bench in Bench::both() {
        let other = HostingServer::start(HostingKind::GitHub);
        let place = format!("{}/api/graphql", other.address());
        let error = bench.failure(HostingMischief::RedirectsTo(place)).await;
        assert!(
            matches!(error, HostingError::InvalidAnswer { .. }),
            "{error}"
        );
        assert_eq!(other.requests(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn a_server_that_is_not_there_is_unreachable() {
    let [bench, _] = Bench::both();
    let token = SecretText::new("any");
    let nobody = talea_core::ServerAddress::parse("http://127.0.0.1:1").unwrap();
    let site = talea_hosting::HostingSite {
        server: nobody,
        ..bench.site.clone()
    };
    let talk = talea_hosting::Talk {
        site: &site,
        ..bench.talk(&token)
    };
    let error = ReadViewer.make(talk).await.unwrap_err();
    assert!(matches!(error, HostingError::Unreachable { .. }), "{error}");
}
