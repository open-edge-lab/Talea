//! Account con cui ci si è già fatti riconoscere, per chi non ha un portachiavi. Restano solo in memoria.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::SecretText;
use talea_git::AccountPlace;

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
