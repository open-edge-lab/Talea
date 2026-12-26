//! Copie esatte delle modifiche che si trovano in uno stash.
//!
//! Uno stash contiene i file come li registrerebbe git, cioè dopo i filtri. Alcuni non si possono invertire:
//! per esempio quelli che tolgono i risultati da un notebook. Finché Talea resta aperta, chi riprende le
//! modifiche ritrova i byte di prima.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::CommitId;

use super::local_work::LocalWork;

/// Di ogni file si ricorda solo dove si trova la copia: lo spazio dipende da quanti sono.
const MOST_COPIES: usize = 20;

#[derive(Debug, Default)]
pub struct ExactCopies(Mutex<VecDeque<(CommitId, LocalWork)>>);

impl ExactCopies {
    pub fn remember(&self, stash: CommitId, work: LocalWork) {
        let mut copies = self.lock();
        if copies.len() == MOST_COPIES {
            copies.pop_front();
        }
        copies.push_back((stash, work));
    }

    pub fn of(&self, stash: CommitId) -> Option<LocalWork> {
        let copies = self.lock();
        let mut known = copies.iter().filter(|(known, _)| *known == stash);
        known.next().map(|(_, work)| work.clone())
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<(CommitId, LocalWork)>> {
        // Si aggiunge o si toglie un elemento alla volta: resta valido anche dopo un panico altrove.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
