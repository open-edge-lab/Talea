//! Le due parti del canale, nello stesso processo.

use std::ffi::OsString;
use std::sync::Arc;
use std::time::Duration;

use talea_core::{QuestionAbout, QuestionAnswer, SecretText};

use super::{Address, Asked, CHANNEL, QuestionChannel, SECRET, ask};
use crate::network::desk::QuestionDesk;

fn found(channel: &QuestionChannel, name: &str) -> OsString {
    let mut variables = channel.variables().into_iter();
    let found = variables.find(|(known, _)| *known == name);
    found.unwrap().1
}

/// Come farebbe il programma avviato da git.
async fn ask_with(channel: &QuestionChannel, secret: String, text: &str) -> Option<String> {
    let address = Address::from(found(channel, CHANNEL));
    let text = text.to_owned();
    let asking = tokio::task::spawn_blocking(move || ask(&address, &Asked { secret, text }));
    asking.await.unwrap().ok().flatten()
}

#[tokio::test]
async fn a_question_reaches_the_user_and_comes_back() {
    let desk = Arc::new(QuestionDesk::new(Arc::default(), false));
    let channel = QuestionChannel::open(Arc::clone(&desk)).unwrap();
    let secret = found(&channel, SECRET).into_string().unwrap();
    for answer in [
        QuestionAnswer::Text {
            text: SecretText::new("però \"sì\"\\ 🌱"),
        },
        QuestionAnswer::Refused,
    ] {
        let answering = async {
            let question = loop {
                match desk.waiting() {
                    Some(question) => break question,
                    None => tokio::time::sleep(Duration::from_millis(5)).await,
                }
            };
            let key = "/home/me/.ssh/id".to_owned();
            assert_eq!(question.about, QuestionAbout::Passphrase { key });
            assert!(desk.answer(question.id, answer.clone()));
        };
        let asking = ask_with(
            &channel,
            secret.clone(),
            "Enter passphrase for key '/home/me/.ssh/id': ",
        );
        let (received, ()) = tokio::join!(asking, answering);
        let expected = match answer {
            QuestionAnswer::Text { .. } => Some("però \"sì\"\\ 🌱".to_owned()),
            _ => None,
        };
        assert_eq!(received, expected);
    }
}

#[tokio::test]
async fn strangers_get_no_answer_and_ask_nothing() {
    let desk = Arc::new(QuestionDesk::new(Arc::default(), false));
    let channel = QuestionChannel::open(Arc::clone(&desk)).unwrap();
    let received = ask_with(
        &channel,
        "guessed".to_owned(),
        "Password for 'https://a.b': ",
    )
    .await;
    assert_eq!(received, None);
    assert!(desk.waiting().is_none());
}
