//! Da dove arriva un account quando git ne ha bisogno, prima di chiederlo all'utente.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::SecretText;
use talea_git::AccountPlace;

use crate::accounts::Accounts;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub user: String,
    pub password: SecretText,
}

impl Account {
    /// Vero se è di quell'utente. Git può non sapere ancora chi si collega, e allora vanno bene tutti.
    pub fn is_of(&self, user: Option<&str>) -> bool {
        user.is_none_or(|user| user == self.user)
    }
}

/// Dove cercare un account.
#[derive(Debug, Clone)]
pub struct AccountSources {
    pub known: Arc<KnownAccounts>,
    pub connected: Arc<Accounts>,
}

#[cfg(test)]
impl AccountSources {
    /// Nessun account collegato.
    pub fn written(known: Arc<KnownAccounts>) -> Self {
        use crate::accounts::{HostingServices, PictureShelf, Vault};
        use crate::settings::Settings;

        let services = HostingServices::public();
        let connected = Accounts::new(
            services,
            Vault::Missing,
            Settings::forgetful(),
            PictureShelf::new(None),
        );
        let connected = Arc::new(connected);
        Self { known, connected }
    }
}

/// Account con cui ci si è già fatti riconoscere, per chi non ha un portachiavi. Restano solo in memoria.
#[derive(Debug, Default)]
pub struct KnownAccounts(Mutex<HashMap<AccountPlace, Account>>);

impl KnownAccounts {
    pub fn of(&self, place: &AccountPlace) -> Option<Account> {
        self.lock().get(place).cloned()
    }

    pub fn remember(&self, place: AccountPlace, account: Account) {
        self.lock().insert(place, account);
    }

    /// Il server non lo accetta più.
    pub fn forget(&self, place: &AccountPlace, account: &Account) {
        let mut known = self.lock();
        if known.get(place) == Some(account) {
            known.remove(place);
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<AccountPlace, Account>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
