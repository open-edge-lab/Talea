//! Il banco a cui arrivano le domande di un comando in rete. Le mostra all'utente una alla volta.

mod handing;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{NetworkQuestion, QuestionAbout, QuestionAnswer, SecretText, ServerAddress};
use talea_git::Keychains;
use tokio::sync::oneshot;

use self::handing::UsedAccount;
use super::accounts::AccountSources;
use super::other_keychains::OtherKeychains;
use super::prompt::question_in;

/// Due domande non hanno mai lo stesso numero, nemmeno in repository diversi.
static NEXT_QUESTION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct QuestionDesk {
    accounts: AccountSources,
    keychains: Keychains,
    /// Server con un account collegato, nell'ordine in cui git li conosce. Lì si rivolge solo a questo banco.
    connected: Vec<ServerAddress>,
    /// Chi va interrogato al posto di git, per quei server.
    others: Option<OtherKeychains>,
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
            connected: Vec::new(),
            others: None,
            is_silent,
            turn: tokio::sync::Mutex::default(),
            state: Mutex::default(),
        }
    }

    /// Indica i server per cui git si rivolge solo a questo banco, e chi sentire prima di usare l'account collegato.
    pub fn alone_at(mut self, connected: Vec<ServerAddress>, others: OtherKeychains) -> Self {
        self.connected = connected;
        self.others = Some(others);
        self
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

    /// Risposta a ciò che chiede ssh. Niente se l'utente non vuole rispondere.
    pub async fn text(&self, asked: &str) -> Option<SecretText> {
        let _turn = self.turn.lock().await;
        match self.show(question_in(asked)).await? {
            QuestionAnswer::Text { text } => Some(text),
            QuestionAnswer::Confirmed => Some(SecretText::new("yes")),
            QuestionAnswer::Account { .. } | QuestionAnswer::Refused => None,
        }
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
