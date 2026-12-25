//! Token con cui il browser si fa riconoscere dopo l'accesso.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::secret::{Fingerprint, Secret};

/// Una scheda dimenticata aperta smette di valere dopo una giornata di lavoro.
const IDLE_LIMIT: Duration = Duration::from_hours(12);

/// Sessioni attive, tenute solo in memoria: riavviare il servizio le chiude tutte.
#[derive(Debug, Default)]
pub struct Sessions {
    last_use: Mutex<HashMap<Fingerprint, Instant>>,
}

impl Sessions {
    pub fn start(&self, now: Instant) -> Result<Secret, getrandom::Error> {
        let token = Secret::generate()?;
        let mut sessions = self.lock();
        sessions.retain(|_, last_use| is_active(*last_use, now));
        sessions.insert(token.fingerprint(), now);
        Ok(token)
    }

    /// Riconosce un token e ne prolunga la validità.
    pub fn accept(&self, token: &str, now: Instant) -> Option<Fingerprint> {
        let session = Fingerprint::of(token);
        let mut sessions = self.lock();
        let last_use = sessions.get_mut(&session)?;
        if !is_active(*last_use, now) {
            return None;
        }
        *last_use = now;
        Some(session)
    }

    /// Dice se una sessione vale ancora, senza prolungarla.
    pub fn is_active(&self, session: &Fingerprint, now: Instant) -> bool {
        let last_use = self.lock().get(session).copied();
        last_use.is_some_and(|last_use| is_active(last_use, now))
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Fingerprint, Instant>> {
        // Le operazioni sulla mappa non possono interrompersi a metà.
        self.last_use.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn is_active(last_use: Instant, now: Instant) -> bool {
    now.duration_since(last_use) < IDLE_LIMIT
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::{IDLE_LIMIT, Sessions};

    #[test]
    fn only_issued_tokens_are_accepted() {
        let sessions = Sessions::default();
        let now = Instant::now();
        let token = sessions.start(now).unwrap();

        assert!(sessions.accept(token.reveal(), now).is_some());
        assert!(sessions.accept("invented", now).is_none());
        assert!(sessions.accept("", now).is_none());
    }

    #[test]
    fn use_extends_a_session_and_inactivity_ends_it() {
        let sessions = Sessions::default();
        let start = Instant::now();
        let token = sessions.start(start).unwrap();
        let accept = |now| sessions.accept(token.reveal(), now);

        assert!(accept(start + IDLE_LIMIT / 2).is_some());
        assert!(accept(start + IDLE_LIMIT).is_some());
        assert!(accept(start + IDLE_LIMIT * 2).is_none());
    }

    /// Una scheda in ascolto non deve tenere valido l'accesso per sempre.
    #[test]
    fn checking_a_session_does_not_extend_it() {
        let sessions = Sessions::default();
        let start = Instant::now();
        let token = sessions.start(start).unwrap();
        let session = sessions.accept(token.reveal(), start).unwrap();

        assert!(sessions.is_active(&session, start + IDLE_LIMIT / 2));
        assert!(!sessions.is_active(&session, start + IDLE_LIMIT));
    }
}
