//! Account con cui ci si è già fatti riconoscere, per chi non ha un portachiavi. Restano solo in memoria.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::SecretText;

use super::prompt::Place;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub user: String,
    pub password: SecretText,
}

#[derive(Debug, Default)]
pub struct KnownAccounts(Mutex<HashMap<Place, Account>>);

impl KnownAccounts {
    pub fn of(&self, place: &Place) -> Option<Account> {
        self.lock().get(place).cloned()
    }

    pub fn remember(&self, place: Place, account: Account) {
        self.lock().insert(place, account);
    }

    /// Il server non lo accetta più.
    pub fn forget(&self, place: &Place) {
        self.lock().remove(place);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Place, Account>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
