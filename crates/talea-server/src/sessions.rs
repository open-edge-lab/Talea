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
    pub fn accept(&self, token: &str, now: Instant) -> bool {
        match self.lock().get_mut(&Fingerprint::of(token)) {
            Some(last_use) if is_active(*last_use, now) => {
                *last_use = now;
                true
            }
            _ => false,
        }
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

        assert!(sessions.accept(token.reveal(), now));
        assert!(!sessions.accept("invented", now));
        assert!(!sessions.accept("", now));
    }

    #[test]
    fn use_extends_a_session_and_inactivity_ends_it() {
        let sessions = Sessions::default();
        let start = Instant::now();
        let token = sessions.start(start).unwrap();
        let almost = start + IDLE_LIMIT / 2;

        assert!(sessions.accept(token.reveal(), almost));
        assert!(sessions.accept(token.reveal(), start + IDLE_LIMIT));
        assert!(!sessions.accept(token.reveal(), start + IDLE_LIMIT * 2));
    }
}
