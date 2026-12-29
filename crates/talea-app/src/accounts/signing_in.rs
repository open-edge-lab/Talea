//! L'accesso in corso: ce n'è uno alla volta, e l'utente può ripensarci.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_hosting::{HostingSite, SignInCode};
use tokio_util::sync::CancellationToken;

#[derive(Debug)]
pub struct SigningIn {
    pub site: HostingSite,
    pub code: SignInCode,
    pub interruption: CancellationToken,
}

#[derive(Debug, Default)]
pub struct SignInSlot(Mutex<Option<Arc<SigningIn>>>);

impl SignInSlot {
    /// Chi ne comincia un altro rinuncia a quello di prima.
    pub fn begin(&self, site: HostingSite, code: SignInCode) {
        let next = SigningIn {
            site,
            code,
            interruption: CancellationToken::new(),
        };
        if let Some(former) = self.lock().replace(Arc::new(next)) {
            former.interruption.cancel();
        }
    }

    /// Quello con questo codice. Niente se intanto ne è cominciato un altro.
    pub fn current(&self, user_code: &str) -> Option<Arc<SigningIn>> {
        let current = self.lock().clone();
        current.filter(|current| current.code.user_code == user_code)
    }

    /// Pagina in cui scrivere il codice.
    pub fn page(&self) -> Option<String> {
        let current = self.lock();
        current.as_ref().map(|current| current.code.page.clone())
    }

    /// Da qui in poi il codice non serve più.
    pub fn interrupt(&self) {
        if let Some(former) = self.lock().take() {
            former.interruption.cancel();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<SigningIn>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
