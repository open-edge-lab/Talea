//! Quanto spesso avvisare chi guarda un repository.

use std::time::Duration;

use tokio::time::Instant;

use super::RepositoryChange;

/// Un comando di git tocca più file, uno dopo l'altro: si aspetta che abbia finito.
const SETTLE: Duration = Duration::from_millis(100);
/// Distanza minima fra due avvisi che riguardano i branch.
const REFERENCES_INTERVAL: Duration = Duration::from_millis(300);
/// Distanza minima fra due avvisi che riguardano solo i file. Raddoppia mentre le modifiche
/// continuano: durante una compilazione, rileggere lo stato di continuo rallenterebbe il PC.
const SHORTEST_FILES_INTERVAL: Duration = Duration::from_millis(500);
const LONGEST_FILES_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct Pace {
    last: Option<Instant>,
    files_interval: Duration,
    /// Primo momento in cui si è visto ciò che resta da comunicare.
    pending: Option<(RepositoryChange, Instant)>,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            last: None,
            files_interval: SHORTEST_FILES_INTERVAL,
            pending: None,
        }
    }
}

impl Pace {
    /// Quando comunicare `change`, che si aggiunge a ciò che già aspettava.
    pub fn due(&mut self, change: RepositoryChange, now: Instant) -> Instant {
        let first_seen = match self.pending {
            Some((known, first_seen)) if known == change => first_seen,
            // Alla notizia di un branch si dà di nuovo il tempo di completarsi.
            _ => {
                self.pending = Some((change, now));
                now
            }
        };
        let interval = if change.references {
            REFERENCES_INTERVAL
        } else {
            self.files_interval
        };
        let settled = first_seen + SETTLE;
        self.last
            .map_or(settled, |last| settled.max(last + interval))
    }

    pub fn reported(&mut self, now: Instant) {
        let is_continuing = self
            .last
            .is_some_and(|last| now - last < self.files_interval * 2);
        self.files_interval = if is_continuing {
            (self.files_interval * 2).min(LONGEST_FILES_INTERVAL)
        } else {
            SHORTEST_FILES_INTERVAL
        };
        self.last = Some(now);
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;

    use super::{LONGEST_FILES_INTERVAL, Pace, SETTLE};
    use crate::watch::RepositoryChange;

    const FILES: RepositoryChange = RepositoryChange {
        references: false,
        files: true,
    };

    #[test]
    fn single_change_is_reported_as_soon_as_it_settles() {
        let start = Instant::now();
        let mut pace = Pace::default();
        assert_eq!(pace.due(FILES, start), start + SETTLE);
        // Altre modifiche nel frattempo non spostano l'avviso.
        assert_eq!(pace.due(FILES, start + SETTLE / 2), start + SETTLE);
    }

    #[test]
    fn continuous_changes_are_reported_less_and_less_often() {
        let start = Instant::now();
        let end = start + Duration::from_mins(1);
        let mut pace = Pace::default();
        let mut now = start;
        let mut reports = 0;
        while now < end {
            now = pace.due(FILES, now);
            pace.reported(now);
            reports += 1;
        }
        assert!((10..20).contains(&reports), "{reports} reports in a minute");

        // Dopo una pausa si torna subito pronti.
        let later = now + LONGEST_FILES_INTERVAL * 3;
        assert_eq!(pace.due(FILES, later), later + SETTLE);
        pace.reported(later + SETTLE);
        let next = pace.due(FILES, later + SETTLE);
        assert_eq!(next, later + SETTLE + super::SHORTEST_FILES_INTERVAL);
    }

    #[test]
    fn branches_do_not_wait_for_noisy_files() {
        let start = Instant::now();
        let mut pace = Pace::default();
        for _ in 0..10 {
            pace.reported(start);
        }
        let now = start + Duration::from_secs(1);
        assert!(pace.due(FILES, now) > now + Duration::from_secs(3));
        let everything = RepositoryChange::EVERYTHING;
        assert_eq!(pace.due(everything, now), now + SETTLE);
    }
}
