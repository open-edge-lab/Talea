use std::sync::Arc;
use std::time::Duration;

use talea_core::{QuestionAbout, QuestionAnswer, SecretText};
use talea_git::{AccountPlace, KeptAccount, Keychains};

use super::{AccountSources, QuestionDesk};
use crate::network::{Account, KnownAccounts};

async fn shown(desk: &QuestionDesk) -> (u64, QuestionAbout) {
    loop {
        if let Some(question) = desk.waiting() {
            return (question.id, question.about);
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

fn place(server: &str) -> AccountPlace {
    AccountPlace::new("https", server, None).unwrap()
}

fn account(user: &str, password: &str) -> Account {
    Account {
        user: user.to_owned(),
        password: SecretText::new(password),
    }
}

fn written(user: &str, password: &str, is_kept: bool) -> QuestionAnswer {
    QuestionAnswer::Account {
        user: user.to_owned(),
        password: SecretText::new(password),
        is_kept,
    }
}

#[tokio::test]
async fn an_account_is_asked_once_for_each_command() {
    let known = Arc::new(KnownAccounts::default());
    let desk = QuestionDesk::new(
        AccountSources::written(Arc::clone(&known)),
        Keychains::default(),
        false,
    );
    let answering = async {
        let (id, about) = shown(&desk).await;
        let expected = QuestionAbout::Account {
            server: "example.com".to_owned(),
            user: None,
            can_be_kept: false,
            is_exposed: false,
        };
        assert_eq!(about, expected);
        assert!(!desk.answer(id + 1, QuestionAnswer::Refused), "another one");
        assert!(desk.answer(id, written("me", "secret", true)));
    };
    let (given, ()) = tokio::join!(desk.account(place("example.com"), None, None), answering);
    assert_eq!(given, Some(account("me", "secret")));
    assert!(desk.waiting().is_none());
    // Un secondo programma dello stesso comando non lo chiede di nuovo.
    let again = desk
        .account(place("example.com"), Some("me".to_owned()), None)
        .await;
    assert_eq!(again, given);
    assert_eq!(
        known.of(&place("example.com")),
        None,
        "nobody accepted it yet"
    );
    desk.accepted(&place("example.com"), Some("me")).await;
    assert_eq!(known.of(&place("example.com")), given);
    assert_eq!(desk.unwanted(), []);

    // La volta dopo nemmeno, e vale anche per ciò che parte da solo.
    let next = QuestionDesk::new(
        AccountSources::written(Arc::clone(&known)),
        Keychains::default(),
        true,
    );
    assert_eq!(next.account(place("example.com"), None, None).await, given);
    let other_user = next
        .account(place("example.com"), Some("other".to_owned()), None)
        .await;
    assert_eq!(other_user, None);
    assert_eq!(next.account(place("example.org"), None, None).await, None);
    next.refused(&place("example.com"), Some("me")).await;
    assert_eq!(known.of(&place("example.com")), None);
}

#[tokio::test]
async fn an_unwanted_account_is_never_remembered() {
    let known = Arc::new(KnownAccounts::default());
    let desk = QuestionDesk::new(
        AccountSources::written(Arc::clone(&known)),
        Keychains::default(),
        false,
    );
    let answering = async {
        let (id, _) = shown(&desk).await;
        assert!(desk.answer(id, written("me", "secret", false)));
    };
    tokio::join!(desk.account(place("example.com"), None, None), answering);
    desk.accepted(&place("example.com"), Some("me")).await;
    assert_eq!(known.of(&place("example.com")), None);
    let written = KeptAccount::written(&place("example.com"), "me", &SecretText::new("secret"));
    assert_eq!(desk.unwanted(), [written.unwrap()]);
}

/// Un server di ssh può scrivere ciò che vuole, anche la frase con cui git chiederebbe la password di un altro.
#[tokio::test]
async fn a_sentence_never_opens_a_known_account() {
    let known = Arc::new(KnownAccounts::default());
    known.remember(place("github.com"), account("me", "secret"));
    let desk = QuestionDesk::new(AccountSources::written(known), Keychains::default(), false);
    for asked in [
        "Username for 'https://github.com': ",
        "Password for 'https://me@github.com': ",
        "me@github.com's password: ",
    ] {
        let refusing = async {
            let (id, about) = shown(&desk).await;
            let text = asked.trim().to_owned();
            assert_eq!(about, QuestionAbout::Other { text });
            assert!(desk.answer(id, QuestionAnswer::Refused));
        };
        let (answer, ()) = tokio::join!(desk.text(asked), refusing);
        assert_eq!(answer, None);
    }
}

#[tokio::test]
async fn a_question_leaves_with_whoever_asked_it() {
    let desk = QuestionDesk::default();
    let asking = desk.text("Confirm user presence for key ED25519-SK");
    let gone = tokio::time::timeout(Duration::from_millis(20), asking).await;
    assert!(gone.is_err());
    assert!(desk.waiting().is_none());
}
