//! Accesso con un codice, e rinnovo del permesso.

use std::time::Duration;

use talea_hosting::{
    Access, HostingError, ReadViewer, ServiceCall, SignInAnswer, ask_sign_in_code, await_sign_in,
    renew,
};
use talea_testkit::HostingMischief;

use crate::{APP, Bench};

impl Bench {
    async fn sign_in(&self) -> Access {
        let code = ask_sign_in_code(&self.http, &self.site, APP).await.unwrap();
        self.server.confirm(&code.user_code, "giulia");
        let answer = await_sign_in(&self.http, &self.site, APP, &code).await;
        let SignInAnswer::Confirmed(access) = answer.unwrap() else {
            panic!("the code was confirmed");
        };
        access
    }
}

#[tokio::test]
async fn a_confirmed_code_becomes_an_account() {
    for bench in Bench::both() {
        let code = ask_sign_in_code(&bench.http, &bench.site, APP).await;
        let code = code.unwrap();
        assert!(
            code.page.starts_with(bench.server.address()),
            "{}",
            code.page
        );
        let confirming = async {
            // L'utente ci mette un po'.
            tokio::time::sleep(Duration::from_millis(350)).await;
            bench.server.confirm(&code.user_code, "giulia");
        };
        let awaiting = await_sign_in(&bench.http, &bench.site, APP, &code);
        let (answer, ()) = tokio::join!(awaiting, confirming);
        let SignInAnswer::Confirmed(access) = answer.unwrap() else {
            panic!("the code was confirmed");
        };
        assert!(access.renewal.is_some() && !access.ends_within(Duration::from_mins(5)));
        let person = ReadViewer.make(bench.talk(&access.token)).await.unwrap();
        assert_eq!(
            (person.login.as_str(), person.name.as_deref()),
            ("giulia", Some("Giulia Ferri"))
        );
    }
}

#[tokio::test]
async fn the_user_can_refuse_or_let_the_code_expire() {
    for bench in Bench::both() {
        let ask = async || {
            let code = ask_sign_in_code(&bench.http, &bench.site, APP).await;
            code.unwrap()
        };
        let refused = ask().await;
        bench.server.refuse(&refused.user_code);
        let answer = await_sign_in(&bench.http, &bench.site, APP, &refused).await;
        assert_eq!(answer.unwrap(), SignInAnswer::Refused);
        let expired = ask().await;
        bench.server.let_expire(&expired.user_code);
        let answer = await_sign_in(&bench.http, &bench.site, APP, &expired).await;
        assert_eq!(answer.unwrap(), SignInAnswer::Expired);
        assert_eq!(bench.server.given_tokens(), 0);
    }
}

#[tokio::test]
async fn a_network_that_is_missing_for_a_while_does_not_end_the_sign_in() {
    let [bench, _] = Bench::both();
    let http = bench
        .http
        .clone()
        .waiting_at_most(Duration::from_millis(200));
    let code = ask_sign_in_code(&bench.http, &bench.site, APP)
        .await
        .unwrap();
    bench.server.confirm(&code.user_code, "giulia");
    bench.server.misbehave(HostingMischief::Hangs);
    let coming_back = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        bench.server.misbehave(HostingMischief::None);
    };
    let awaiting = await_sign_in(&http, &bench.site, APP, &code);
    let (answer, ()) = tokio::join!(awaiting, coming_back);
    assert!(matches!(answer.unwrap(), SignInAnswer::Confirmed(_)));
}

#[tokio::test]
async fn who_is_asked_to_slow_down_goes_on() {
    for bench in Bench::both() {
        let code = ask_sign_in_code(&bench.http, &bench.site, APP)
            .await
            .unwrap();
        bench.server.slow_down();
        bench.server.confirm(&code.user_code, "giulia");
        let answer = await_sign_in(&bench.http, &bench.site, APP, &code).await;
        assert!(matches!(answer.unwrap(), SignInAnswer::Confirmed(_)));
    }
}

#[tokio::test]
async fn a_renewed_access_replaces_the_old_one() {
    for bench in Bench::both() {
        let first = bench.sign_in().await;
        let renewal = first.renewal.clone().unwrap();
        let second = renew(&bench.http, &bench.site, APP, &renewal).await;
        let second = second.unwrap().unwrap();
        ReadViewer.make(bench.talk(&second.token)).await.unwrap();
        let old = ReadViewer.make(bench.talk(&first.token)).await.unwrap_err();
        assert!(
            matches!(old, HostingError::AccountNotAccepted { .. }),
            "{old}"
        );
        // Lo stesso rinnovo vale una volta sola.
        let again = renew(&bench.http, &bench.site, APP, &renewal).await;
        assert_eq!(again.unwrap(), None);
        // Quello nuovo vale ancora.
        ReadViewer.make(bench.talk(&second.token)).await.unwrap();
    }
}

#[tokio::test]
async fn an_access_without_renewal_never_expires_by_itself() {
    let [bench, _] = Bench::both();
    bench.server.give_tokens_without_renewal();
    let access = bench.sign_in().await;
    assert_eq!((access.renewal, access.expires_at), (None, None));
}
