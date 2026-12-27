//! Le due parti del canale, nello stesso processo.

use std::ffi::OsString;
use std::sync::Arc;
use std::time::Duration;

use talea_core::{QuestionAbout, QuestionAnswer, SecretText};

use super::{Address, Asked, CHANNEL, Question, QuestionChannel, SECRET, ask};
use crate::network::desk::QuestionDesk;
use crate::network::keychain::KeychainRequest;

fn found(channel: &QuestionChannel, name: &str) -> OsString {
    let mut variables = channel.variables().into_iter();
    let found = variables.find(|(known, _)| *known == name);
    found.unwrap().1
}

fn secret_of(channel: &QuestionChannel) -> String {
    found(channel, SECRET).into_string().unwrap()
}

fn account_question() -> Question {
    let written = b"protocol=https\nhost=example.com\n\n";
    Question::Git(KeychainRequest::read("get", &written[..]).unwrap())
}

/// Come farebbe il programma avviato da git.
async fn ask_with(
    channel: &QuestionChannel,
    secret: String,
    question: Question,
) -> Option<Vec<String>> {
    let address = Address::from(found(channel, CHANNEL));
    let asking = tokio::task::spawn_blocking(move || ask(&address, &Asked { secret, question }));
    asking.await.unwrap().ok().flatten()
}

/// Risponde alla prossima domanda, che deve essere questa.
async fn reply(desk: &QuestionDesk, about: QuestionAbout, answer: QuestionAnswer) {
    let question = loop {
        match desk.waiting() {
            Some(question) => break question,
            None => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    };
    assert_eq!(question.about, about);
    assert!(desk.answer(question.id, answer));
}

#[tokio::test]
async fn a_question_reaches_the_user_and_comes_back() {
    let desk = Arc::new(QuestionDesk::default());
    let channel = QuestionChannel::open(Arc::clone(&desk)).unwrap();
    let text = QuestionAnswer::Text {
        text: SecretText::new("però \"sì\"\\ 🌱"),
    };
    for (answer, expected) in [
        (text, Some(vec!["però \"sì\"\\ 🌱".to_owned()])),
        (QuestionAnswer::Refused, None),
    ] {
        let question = Question::Ssh("Enter passphrase for key '/home/me/.ssh/id': ".to_owned());
        let key = "/home/me/.ssh/id".to_owned();
        let (received, ()) = tokio::join!(
            ask_with(&channel, secret_of(&channel), question),
            reply(&desk, QuestionAbout::Passphrase { key }, answer),
        );
        assert_eq!(received, expected);
    }
}

#[tokio::test]
async fn git_receives_an_account_in_its_own_words() {
    for (password, expected) in [
        ("one two", Some(vec!["username=me", "password=one two"])),
        // Una riga in più direbbe a git qualcosa che l'utente non ha scritto.
        ("one\nhost=evil.example", None),
    ] {
        let desk = Arc::new(QuestionDesk::default());
        let channel = QuestionChannel::open(Arc::clone(&desk)).unwrap();
        let about = QuestionAbout::Account {
            server: "example.com".to_owned(),
            user: None,
            can_be_kept: false,
            is_exposed: false,
        };
        let answer = QuestionAnswer::Account {
            user: "me".to_owned(),
            password: SecretText::new(password),
            is_kept: true,
        };
        let (received, ()) = tokio::join!(
            ask_with(&channel, secret_of(&channel), account_question()),
            reply(&desk, about, answer),
        );
        let expected = expected.map(|lines| lines.iter().map(ToString::to_string).collect());
        assert_eq!(received, expected);
    }
}

#[tokio::test]
async fn strangers_get_no_answer_and_ask_nothing() {
    let desk = Arc::new(QuestionDesk::default());
    let channel = QuestionChannel::open(Arc::clone(&desk)).unwrap();
    let received = ask_with(&channel, "guessed".to_owned(), account_question()).await;
    assert_eq!(received, None);
    assert!(desk.waiting().is_none());
}
