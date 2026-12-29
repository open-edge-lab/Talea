//! Il banco a cui arrivano le domande di un comando in rete. Le mostra all'utente una alla volta.

#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{NetworkQuestion, QuestionAbout, QuestionAnswer, SecretText};
use talea_git::{AccountPlace, Keychains};
use tokio::sync::oneshot;

use super::accounts::{Account, AccountSources};
use super::prompt::question_in;

/// Due domande non hanno mai lo stesso numero, nemmeno in repository diversi.
static NEXT_QUESTION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct QuestionDesk {
    accounts: AccountSources,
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
    source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// L'ha scritto l'utente, e vuole che lo si ricordi.
    Written,
    /// L'ha scritto l'utente, ma solo per questa volta.
    WrittenOnce,
    /// È quello di un servizio: ha già il suo posto, e dura poco.
    Connected,
}

#[cfg(test)]
impl Default for QuestionDesk {
    fn default() -> Self {
        let accounts = AccountSources::written(std::sync::Arc::default());
        Self::new(accounts, Keychains::default(), false)
    }
}

impl QuestionDesk {
    pub fn new(accounts: AccountSources, keychains: Keychains, is_silent: bool) -> Self {
        Self {
            accounts,
            keychains,
            is_silent,
            turn: tokio::sync::Mutex::default(),
            state: Mutex::default(),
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
        let known = self.accounts.known.of(&place);
        let known = known.filter(|account| account.is_of(user.as_deref()));
        let chosen = if let Some(account) = known {
            UsedAccount {
                place,
                account,
                source: Source::Written,
            }
        } else if let Some(account) = self
            .accounts
            .connected
            .for_git(&place, user.as_deref())
            .await
        {
            UsedAccount {
                place,
                account,
                source: Source::Connected,
            }
        } else {
            self.ask_account(place, user).await?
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
        let given = state.used.iter();
        let mut wanted = given.filter(|used| used.source == Source::Written);
        let found = wanted.rfind(|used| used.place == *place && used.account.is_of(user));
        if let Some(UsedAccount { place, account, .. }) = found {
            self.accounts.known.remember(place.clone(), account.clone());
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
            self.accounts.known.forget(&used.place, &used.account);
            if used.source == Source::Connected {
                let token = &used.account.password;
                self.accounts.connected.is_no_longer_accepted(token);
            }
        }
    }

    /// Vero se git può conservare un account da qualche parte.
    pub fn has_keychains(&self) -> bool {
        self.keychains.are_there()
    }

    /// Account da non conservare. Git può averli già messi in un portachiavi, se ce n'è uno.
    pub fn unwanted(&self) -> Vec<(AccountPlace, Account)> {
        let state = self.state();
        let used = state.used.iter();
        let unwanted = used.filter(|used| used.source != Source::Written);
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
            source: if is_kept {
                Source::Written
            } else {
                Source::WrittenOnce
            },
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
