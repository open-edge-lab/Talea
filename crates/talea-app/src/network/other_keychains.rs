//! I portachiavi che l'utente ha già, per i server in cui git si rivolge solo a Talea.
//!
//! Chi usa Git Credential Manager, o un altro, non deve notare differenze: se conosce già un account risponde lui, e solo
//! se non sa nulla si usa quello collegato.

use std::sync::Arc;

use talea_git::{AccountPlace, AccountVerdict, ChangingGit, KeptAccount};

use crate::open_repositories::OpenRepository;

#[derive(Debug)]
pub struct OtherKeychains {
    repository: Arc<OpenRepository>,
    git: ChangingGit,
}

impl OtherKeychains {
    pub fn new(repository: Arc<OpenRepository>, git: ChangingGit) -> Self {
        Self { repository, git }
    }

    /// Un account che conoscono già. Non aprono finestre per chiederlo.
    pub async fn find(&self, place: &AccountPlace, user: Option<&str>) -> Option<KeptAccount> {
        let layout = self.repository.layout();
        let found = KeptAccount::find(&self.git, layout, place, user).await;
        found.unwrap_or_else(|error| {
            tracing::warn!(%error, "the keychains could not be asked");
            None
        })
    }

    /// Dice loro com'è andata, come farebbe git.
    pub async fn tell(&self, account: &KeptAccount, verdict: AccountVerdict) {
        let telling = account.tell(&self.git, self.repository.layout(), verdict);
        if let Err(error) = telling.await {
            tracing::warn!(%error, ?verdict, "the keychains were not told about an account");
        }
    }
}
