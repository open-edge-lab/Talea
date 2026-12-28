//! Il banco a cui arrivano le domande di un comando in rete. Le mostra all'utente una alla volta.

#[cfg(test)]
mod tests;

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
        if self.is_silent && place.is_exposed() {
            // Da sola Talea non manda una password in chiaro: ci si può essere arrivati anche da un altro indirizzo.
            return None;
        }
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
