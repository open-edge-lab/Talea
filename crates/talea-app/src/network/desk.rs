//! Il banco a cui arrivano le domande di un comando in rete. Le mostra all'utente una alla volta.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::{NetworkQuestion, QuestionAbout, QuestionAnswer, SecretText};
use tokio::sync::oneshot;

use super::accounts::{Account, KnownAccounts};
use super::prompt::{Place, Prompt};

/// Due domande non hanno mai lo stesso numero, nemmeno in repository diversi.
static NEXT_QUESTION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct QuestionDesk {
    known: Arc<KnownAccounts>,
    /// Vero se git ha un portachiavi in cui conservare ciò che funziona.
    has_keychain: bool,
    /// Chi fa la seconda domanda aspetta che si risponda alla prima.
    turn: tokio::sync::Mutex<()>,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    waiting: Option<Waiting>,
    used: Vec<UsedAccount>,
}

#[derive(Debug)]
struct Waiting {
    question: NetworkQuestion,
    reply: oneshot::Sender<QuestionAnswer>,
}

/// Account consegnato a git durante questo comando.
#[derive(Debug, Clone)]
pub struct UsedAccount {
    pub place: Place,
    pub account: Account,
    /// Falso se l'utente non vuole che lo si ricordi.
    pub is_kept: bool,
    /// Vero se lo ha appena scritto l'utente.
    pub is_new: bool,
}

impl QuestionDesk {
    pub fn new(known: Arc<KnownAccounts>, has_keychain: bool) -> Self {
        Self {
            known,
            has_keychain,
            turn: tokio::sync::Mutex::default(),
            state: Mutex::default(),
        }
    }

    pub fn has_keychain(&self) -> bool {
        self.has_keychain
    }

    /// Domanda a cui rispondere adesso.
    pub fn waiting(&self) -> Option<NetworkQuestion> {
        let state = self.state();
        state
            .waiting
            .as_ref()
            .map(|waiting| waiting.question.clone())
    }

    /// Falso se la domanda non c'è più: il comando è finito, o ne ha fatta un'altra.
    pub fn answer(&self, id: u64, answer: QuestionAnswer) -> bool {
        let waiting = self
            .state()
            .waiting
            .take_if(|waiting| waiting.question.id == id);
        waiting.is_some_and(|waiting| waiting.reply.send(answer).is_ok())
    }

    pub fn used(&self) -> Vec<UsedAccount> {
        self.state().used.clone()
    }

    /// Risposta a ciò che chiede git, o ssh. Niente se l'utente non vuole rispondere.
    pub async fn ask(&self, text: &str) -> Option<SecretText> {
        let _turn = self.turn.lock().await;
        match Prompt::read(text) {
            Prompt::User { place } => {
                let chosen = match self.known.of(&place) {
                    Some(account) => UsedAccount {
                        place,
                        account,
                        is_kept: true,
                        is_new: false,
                    },
                    None => self.ask_account(place, None).await?,
                };
                let name = SecretText::new(chosen.account.user.clone());
                self.state().used.push(chosen);
                Some(name)
            }
            Prompt::Password { place, user } => {
                let is_same = |used: &&UsedAccount| {
                    used.place == place && (used.account.user == user || user.is_empty())
                };
                let given = self.state().used.iter().rfind(is_same).cloned();
                if let Some(given) = given {
                    return Some(given.account.password);
                }
                let known = self.known.of(&place);
                if let Some(account) = known.filter(|known| known.user == user) {
                    return Some(account.password);
                }
                let chosen = self.ask_account(place, Some(user)).await?;
                let password = chosen.account.password.clone();
                self.state().used.push(chosen);
                Some(password)
            }
            Prompt::Other(about) => match self.show(about).await? {
                QuestionAnswer::Text { text } => Some(text),
                QuestionAnswer::Confirmed => Some(SecretText::new("yes")),
                QuestionAnswer::Account { .. } | QuestionAnswer::Refused => None,
            },
        }
    }

    async fn ask_account(&self, place: Place, user: Option<String>) -> Option<UsedAccount> {
        let about = QuestionAbout::Account {
            server: place.server().to_owned(),
            user: user.clone(),
            can_be_kept: self.has_keychain && place.address().is_some(),
        };
        let QuestionAnswer::Account {
            user: written,
            password,
            is_kept,
        } = self.show(about).await?
        else {
            return None;
        };
        Some(UsedAccount {
            place,
            account: Account {
                user: user.unwrap_or(written),
                password,
            },
            is_kept,
            is_new: true,
        })
    }

    /// Se chi ha fatto la domanda se ne va, la domanda sparisce.
    async fn show(&self, about: QuestionAbout) -> Option<QuestionAnswer> {
        let id = NEXT_QUESTION.fetch_add(1, Ordering::Relaxed);
        let (reply, answer) = oneshot::channel();
        let question = NetworkQuestion { id, about };
        self.state().waiting = Some(Waiting { question, reply });
        let _shown = Shown { desk: self, id };
        answer.await.ok()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Shown<'a> {
    desk: &'a QuestionDesk,
    id: u64,
}

impl Drop for Shown<'_> {
    fn drop(&mut self) {
        let mut state = self.desk.state();
        state
            .waiting
            .take_if(|waiting| waiting.question.id == self.id);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use talea_core::{QuestionAbout, QuestionAnswer, SecretText};

    use super::{Account, KnownAccounts, Prompt, QuestionDesk};

    async fn shown(desk: &QuestionDesk) -> (u64, QuestionAbout) {
        loop {
            if let Some(question) = desk.waiting() {
                return (question.id, question.about);
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    fn account(user: &str, password: &str) -> QuestionAnswer {
        QuestionAnswer::Account {
            user: user.to_owned(),
            password: SecretText::new(password),
            is_kept: true,
        }
    }

    #[tokio::test]
    async fn name_and_password_are_one_question() {
        let desk = QuestionDesk::new(Arc::default(), true);
        let asking = async {
            let user = desk.ask("Username for 'https://example.com': ").await;
            let password = desk.ask("Password for 'https://me@example.com': ").await;
            (user.unwrap(), password.unwrap())
        };
        let answering = async {
            let (id, about) = shown(&desk).await;
            let expected = QuestionAbout::Account {
                server: "example.com".to_owned(),
                user: None,
                can_be_kept: true,
            };
            assert_eq!(about, expected);
            assert!(!desk.answer(id + 1, QuestionAnswer::Refused), "another one");
            assert!(desk.answer(id, account("me", "secret")));
        };
        let ((user, password), ()) = tokio::join!(asking, answering);
        assert_eq!((user.reveal(), password.reveal()), ("me", "secret"));
        assert!(desk.waiting().is_none());
        assert_eq!(desk.used().len(), 1);
    }

    #[tokio::test]
    async fn a_known_account_is_not_asked_again() {
        let known = Arc::new(KnownAccounts::default());
        let account = Account {
            user: "me".to_owned(),
            password: SecretText::new("secret"),
        };
        let Prompt::User { place } = Prompt::read("Username for 'https://example.com': ") else {
            panic!("not a user name")
        };
        known.remember(place, account);
        let desk = QuestionDesk::new(known, false);
        for (asked, answer) in [
            ("Username for 'https://example.com': ", "me"),
            ("Password for 'https://me@example.com': ", "secret"),
        ] {
            let answered = desk.ask(asked).await.unwrap();
            assert_eq!(answered.reveal(), answer);
        }
    }

    #[tokio::test]
    async fn a_question_leaves_with_whoever_asked_it() {
        let desk = QuestionDesk::new(Arc::default(), false);
        let asking = desk.ask("Confirm user presence for key ED25519-SK");
        let gone = tokio::time::timeout(Duration::from_millis(20), asking).await;
        assert!(gone.is_err());
        assert!(desk.waiting().is_none());
        let refusing = async {
            let (id, _) = shown(&desk).await;
            assert!(desk.answer(id, QuestionAnswer::Refused));
        };
        let (answer, ()) = tokio::join!(desk.ask("Something else? "), refusing);
        assert_eq!(answer, None);
    }
}
