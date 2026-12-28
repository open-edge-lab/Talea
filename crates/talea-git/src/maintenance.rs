//! Riordino dei dati di un repository.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::ChangingGit;
use crate::settings::read_settings;

/// Quanto git conserva di solito ciò che nessun commit indica.
const USUAL_DAYS: u32 = 14;

/// Riordina i dati di git, se ne hanno accumulati abbastanza. Dal terminale lo fa ogni fetch, prima di finire: può
/// durare minuti, quindi Talea lo impedisce ai propri comandi e lo chiede a parte.
///
/// Fra ciò che nessun commit indica ci sono anche le copie con cui Annulla rimette i file: se il repository chiede di
/// eliminarle subito, aspettano comunque quanto al solito.
pub async fn tidy_up(git: &ChangingGit, repository: &RepositoryLayout) -> Result<(), GitError> {
    let settings = read_settings(git.reader(), repository).await?;
    let mut change = git.change(repository, "maintenance", ["run", "--auto", "--quiet"]);
    let expiry = settings
        .iter()
        .rfind(|setting| setting.key == "gc.pruneexpire");
    if expiry.is_some_and(|expiry| is_soon(&expiry.value)) {
        change = change.with_setting("gc.pruneExpire", format!("{USUAL_DAYS}.days.ago"));
    }
    change.run().await.map(drop)
}

/// Vero per `now`, e per i periodi più brevi del solito. Git li scrive come `3.days.ago`, ma accetta anche gli spazi.
fn is_soon(expiry: &str) -> bool {
    let expiry = expiry.to_ascii_lowercase();
    let mut words = expiry.split(|letter: char| !letter.is_ascii_alphanumeric());
    let (first, unit) = (words.next().unwrap_or_default(), words.next());
    let count = first.parse::<u32>().ok();
    let is_less_than = |days: u32| count.is_some_and(|count| count < days);
    match unit.map(|unit| unit.trim_end_matches('s')) {
        Some("second" | "minute" | "hour") => true,
        Some("day") => is_less_than(USUAL_DAYS),
        Some("week") => is_less_than(USUAL_DAYS / 7),
        _ => ["0", "now", "all", "today", "yesterday"].contains(&first),
    }
}

#[cfg(test)]
mod tests {
    use super::is_soon;

    #[test]
    fn a_short_time_is_recognised() {
        for expiry in [
            "0",
            "now",
            "all",
            "yesterday",
            "5.minutes.ago",
            "3 days ago",
            "1.week.ago",
        ] {
            assert!(is_soon(expiry), "{expiry}");
        }
        for expiry in [
            "2.weeks.ago",
            "14.days.ago",
            "3.months.ago",
            "never",
            "2026-01-01",
            "",
        ] {
            assert!(!is_soon(expiry), "{expiry}");
        }
    }
}
