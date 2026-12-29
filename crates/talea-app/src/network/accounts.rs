//! Da dove arriva un account quando git ne ha bisogno, prima di chiederlo all'utente.

use std::collections::{HashMap, HashSet};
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

/// Ciò che si è imparato collegandosi. Resta solo in memoria.
#[derive(Debug, Default)]
pub struct KnownAccounts(Mutex<Known>);

#[derive(Debug, Default)]
struct Known {
    /// Account con cui ci si è già fatti riconoscere, per chi non ha un portachiavi.
    accounts: HashMap<AccountPlace, Account>,
    /// Posti per cui i portachiavi dell'utente non conoscono nulla, mentre l'account collegato va bene, e il nome che
    /// aveva chiesto git. Chiederlo ogni volta costerebbe mezzo secondo.
    unknown_to_keychains: HashSet<(AccountPlace, Option<String>)>,
}

impl KnownAccounts {
    pub fn of(&self, place: &AccountPlace) -> Option<Account> {
        self.lock().accounts.get(place).cloned()
    }

    pub fn remember(&self, place: AccountPlace, account: Account) {
        self.lock().accounts.insert(place, account);
    }

    /// Il server non lo accetta più.
    pub fn forget(&self, place: &AccountPlace, account: &Account) {
        let accounts = &mut self.lock().accounts;
        if accounts.get(place) == Some(account) {
            accounts.remove(place);
        }
    }

    pub fn is_unknown_to_keychains(&self, place: &AccountPlace, user: Option<&str>) -> bool {
        let asked = (place.clone(), user.map(str::to_owned));
        self.lock().unknown_to_keychains.contains(&asked)
    }

    pub fn is_no_use_asking_keychains(&self, place: &AccountPlace, user: Option<&str>) {
        let asked = (place.clone(), user.map(str::to_owned));
        self.lock().unknown_to_keychains.insert(asked);
    }

    /// Per quel server possono avere qualcosa di nuovo.
    pub fn ask_keychains_again(&self, place: &AccountPlace) {
        let places = &mut self.lock().unknown_to_keychains;
        places.retain(|(known, _)| known != place);
    }

    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
