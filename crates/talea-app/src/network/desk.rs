//! Il banco a cui arrivano le domande di un comando in rete. Le mostra all'utente una alla volta.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::{NetworkQuestion, QuestionAbout, QuestionAnswer, SecretText};
use talea_git::{AccountPlace, Keychains};
use tokio::sync::oneshot;

use super::accounts::{Account, KnownAccounts};
use super::prompt::question_in;

/// Due domande non hanno mai lo stesso numero, nemmeno in repository diversi.
static NEXT_QUESTION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub struct QuestionDesk {
    known: Arc<KnownAccounts>,
    keychains: Keychains,
    /// Vero per ciò che parte da solo: usa gli account che conosce, ma non disturba l'utente.
    is_silent: bool,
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
struct UsedAccount {
    place: AccountPlace,
    account: Account,
    /// Falso se l'utente non vuole che lo si ricordi.
    is_kept: bool,
}

impl QuestionDesk {
    pub fn new(known: Arc<KnownAccounts>, keychains: Keychains, is_silent: bool) -> Self {
        Self {
            known,
            keychains,
            is_silent,
            ..Self::default()
        }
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

    /// Account per git. Niente se l'utente non vuole darlo.
    pub async fn account(&self, place: AccountPlace, user: Option<String>) -> Option<Account> {
        let _turn = self.turn.lock().await;
        // Durante un comando può chiederlo più di un programma.
        let is_same =
            |given: &&UsedAccount| given.place == place && given.account.is_of(user.as_deref());
        let given = self.state().used.iter().rfind(is_same).cloned();
        if let Some(given) = given {
            return Some(given.account);
        }
        let known = self.known.of(&place);
        let known = known.filter(|account| account.is_of(user.as_deref()));
        let chosen = match known {
            Some(account) => UsedAccount {
                place,
                account,
                is_kept: true,
            },
            None => self.ask_account(place, user).await?,
        };
        let account = chosen.account.clone();
        self.state().used.push(chosen);
        Some(account)
    }

    /// Il server lo ha riconosciuto. Se c'è un portachiavi lo sta già conservando git.
    pub fn accepted(&self, place: &AccountPlace, user: Option<&str>) {
        if self.keychains.include(place) {
            return;
        }
        let state = self.state();
        let mut wanted = state.used.iter().filter(|used| used.is_kept);
        let found = wanted.rfind(|used| used.place == *place && used.account.is_of(user));
        if let Some(UsedAccount { place, account, .. }) = found {
            self.known.remember(place.clone(), account.clone());
        }
    }

    /// Il server non lo ha voluto.
    pub fn refused(&self, place: &AccountPlace, user: Option<&str>) {
        self.forget_if(|used| used.place == *place && used.account.is_of(user));
    }

    /// Nessuno di quelli usati bastava: la prossima volta si chiede di nuovo.
    pub fn forget_all(&self) {
        self.forget_if(|_| true);
    }

    fn forget_if(&self, is_wrong: impl Fn(&UsedAccount) -> bool) {
        for used in self.state().used.extract_if(.., |used| is_wrong(used)) {
            self.known.forget(&used.place, &used.account);
        }
    }

    /// Account che l'utente non vuole conservare. Git può averli già messi nel portachiavi.
    pub fn unwanted(&self) -> Vec<(AccountPlace, Account)> {
        let state = self.state();
        let unwanted = state.used.iter().filter(|used| !used.is_kept);
        let unwanted = unwanted.map(|used| (used.place.clone(), used.account.clone()));
        unwanted.collect()
    }

    /// Risposta a ciò che chiede ssh. Niente se l'utente non vuole rispondere.
    pub async fn text(&self, asked: &str) -> Option<SecretText> {
        let _turn = self.turn.lock().await;
        match self.show(question_in(asked)).await? {
            QuestionAnswer::Text { text } => Some(text),
            QuestionAnswer::Confirmed => Some(SecretText::new("yes")),
            QuestionAnswer::Account { .. } | QuestionAnswer::Refused => None,
        }
    }

    async fn ask_account(&self, place: AccountPlace, user: Option<String>) -> Option<UsedAccount> {
        let about = QuestionAbout::Account {
            server: place.server(),
            user: user.clone(),
            can_be_kept: self.keychains.include(&place),
            is_exposed: place.is_exposed(),
        };
        let QuestionAnswer::Account {
            user: written,
            password,
            is_kept,
        } = self.show(about).await?
        else {
            return None;
        };
        let user = user.unwrap_or(written);
        Some(UsedAccount {
            place,
            account: Account { user, password },
            is_kept,
        })
    }

    /// Se chi ha fatto la domanda se ne va, la domanda sparisce.
    async fn show(&self, about: QuestionAbout) -> Option<QuestionAnswer> {
        if self.is_silent {
            return None;
        }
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
    use talea_git::{AccountPlace, Keychains};

    use super::{Account, KnownAccounts, QuestionDesk};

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
        let desk = QuestionDesk::new(Arc::clone(&known), Keychains::default(), false);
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
        let (given, ()) = tokio::join!(desk.account(place("example.com"), None), answering);
        assert_eq!(given, Some(account("me", "secret")));
        assert!(desk.waiting().is_none());
        // Un secondo programma dello stesso comando non lo chiede di nuovo.
        let again = desk
            .account(place("example.com"), Some("me".to_owned()))
            .await;
        assert_eq!(again, given);
        assert_eq!(
            known.of(&place("example.com")),
            None,
            "nobody accepted it yet"
        );
        desk.accepted(&place("example.com"), Some("me"));
        assert_eq!(known.of(&place("example.com")), given);
        assert_eq!(desk.unwanted(), []);

        // La volta dopo nemmeno, e vale anche per ciò che parte da solo.
        let next = QuestionDesk::new(Arc::clone(&known), Keychains::default(), true);
        assert_eq!(next.account(place("example.com"), None).await, given);
        let other_user = next
            .account(place("example.com"), Some("other".to_owned()))
            .await;
        assert_eq!(other_user, None);
        assert_eq!(next.account(place("example.org"), None).await, None);
        next.refused(&place("example.com"), Some("me"));
        assert_eq!(known.of(&place("example.com")), None);
    }

    #[tokio::test]
    async fn an_unwanted_account_is_never_remembered() {
        let known = Arc::new(KnownAccounts::default());
        let desk = QuestionDesk::new(Arc::clone(&known), Keychains::default(), false);
        let answering = async {
            let (id, _) = shown(&desk).await;
            assert!(desk.answer(id, written("me", "secret", false)));
        };
        tokio::join!(desk.account(place("example.com"), None), answering);
        desk.accepted(&place("example.com"), Some("me"));
        assert_eq!(known.of(&place("example.com")), None);
        let expected = [(place("example.com"), account("me", "secret"))];
        assert_eq!(desk.unwanted(), expected);
    }

    /// Un server di ssh può scrivere ciò che vuole, anche la frase con cui git chiederebbe la password di un altro.
    #[tokio::test]
    async fn a_sentence_never_opens_a_known_account() {
        let known = Arc::new(KnownAccounts::default());
        known.remember(place("github.com"), account("me", "secret"));
        let desk = QuestionDesk::new(known, Keychains::default(), false);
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
}
