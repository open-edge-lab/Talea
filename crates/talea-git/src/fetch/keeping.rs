//! Commit a cui portava un branch che qui ha perso il suo posto.
//!
//! La storia di un nome (`git reflog`) sparisce con lui, e nel remoto quel branch può non esserci più. I suoi ultimi
//! commit restano per qualche mese fra i riferimenti di Talea: lì nessun remoto può scrivere, e un nome che si può
//! indovinare non serve.

use std::collections::BTreeSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::download::Download;
use crate::error::GitError;
use crate::known_commits::read_present;
use crate::known_references::KnownReferences;
use crate::object_id::ObjectId;
use crate::reference_changes::ReferenceChange;

/// Segue il giorno, e il commit.
const KEPT: &str = "refs/talea/kept/";

/// Giorni. È quanto dura di solito la storia che tiene git.
const LASTING: u64 = 90;

impl Download<'_> {
    /// Tiene questi commit, e lascia andare quelli di troppo tempo fa. Restituisce quelli che non si è riusciti a
    /// tenere.
    pub(super) async fn keep(
        &self,
        commits: BTreeSet<ObjectId>,
    ) -> Result<BTreeSet<ObjectId>, GitError> {
        if commits.is_empty() {
            return Ok(commits);
        }
        let (git, repository) = (self.git.reader(), self.repository);
        let today = days_since_epoch();
        let known = KnownReferences::read(git, repository, &[KEPT]).await?;
        // Di quelli di prima a git può non essere rimasto nulla.
        let present = read_present(git, repository, &commits).await?;
        let place = |commit: &ObjectId| format!("{KEPT}{today}/{commit}");
        let new = present
            .iter()
            .filter(|commit| known.get(&place(commit)) != Some(**commit));
        let changes = new.map(|commit| ReferenceChange::Create {
            name: place(commit),
            to: *commit,
        });
        let unwritten = self.change(changes.collect()).await;
        let old = known.all().filter(|(name, _)| is_old(name, today));
        let changes = old.map(|(name, _)| ReferenceChange::Remove {
            name: name.to_owned(),
        });
        self.change(changes.collect()).await;
        let unwritten: BTreeSet<_> = unwritten.all().map(ReferenceChange::name).collect();
        let is_unkept = |commit: &ObjectId| unwritten.contains(place(commit).as_str());
        Ok(present.into_iter().filter(is_unkept).collect())
    }
}

/// Vero se quel nome è di troppi giorni fa. Uno che Talea non ha scritto resta com'è.
fn is_old(name: &str, today: u64) -> bool {
    let day = name
        .strip_prefix(KEPT)
        .and_then(|name| name.split_once('/'));
    let day = day.and_then(|(day, _)| day.parse::<u64>().ok());
    day.is_some_and(|day| today.saturating_sub(day) > LASTING)
}

fn days_since_epoch() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().as_secs() / Duration::from_hours(24).as_secs()
}

#[cfg(test)]
mod tests {
    use super::is_old;

    #[test]
    fn commits_are_kept_for_a_while() {
        let today = 20_817;
        for (day, expected) in [
            (20_817, false),
            (20_727, false),
            (20_726, true),
            (99_999, false),
        ] {
            let name = format!("refs/talea/kept/{day}/{}", "1".repeat(40));
            assert_eq!(is_old(&name, today), expected, "{day}");
        }
        for name in [
            "refs/talea/kept/x/1",
            "refs/talea/kept/1",
            "refs/talea/arrived-1-2",
        ] {
            assert!(!is_old(name, today), "{name}");
        }
    }
}
