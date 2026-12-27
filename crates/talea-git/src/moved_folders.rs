//! Cartelle che un branch ha rinominato, mentre l'altro vi aggiungeva dei file.
//!
//! Unendoli git porta quei file nella cartella con il nome nuovo, dove nessuno dei due branch li aveva messi.
//! Se lì ce n'è uno che non conosce, come una configurazione ignorata, lo sostituisce in silenzio.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use talea_core::RepositoryLayout;

use crate::arrivals::Arrival;
use crate::comparison::{Comparison, compare, read_one_sided, read_replayed, read_written};
use crate::error::GitError;
use crate::runner::Git;
use crate::work_file::folded;

/// Cartelle in cui guardare prima di rinunciare a sapere.
const MOST_FOLDERS: usize = 20_000;

/// Vero se git può seguire le cartelle rinominate senza coprire file che non conosce.
///
/// Quali siano lo decide git dal contenuto dei file. Qui si guarda in ogni posto in cui potrebbe portarne.
pub async fn can_follow_folders(
    git: &Git,
    repository: &RepositoryLayout,
    arrivals: &[Arrival],
) -> Result<bool, GitError> {
    let mut names = BTreeSet::new();
    for arrival in arrivals {
        let other = match arrival {
            // Si va a un commit così com'è, senza unire nulla, o lo si è già fatto.
            Arrival::Whole { .. } | Arrival::Merged { .. } | Arrival::Files { .. } => continue,
            Arrival::Merge { commit } => commit.to_string(),
            Arrival::Change { to, .. } => to.clone(),
            Arrival::Replay { onto } => {
                names.extend(read_replayed(git, repository, onto).await?);
                onto.clone()
            }
            Arrival::Steps { commits, .. } => {
                names.extend(read_written(git, repository, commits).await?);
                names.extend(read_one_sided(git, repository, commits).await?);
                continue;
            }
            // Talea non le segue mai, per uno stash. Lo farebbe git, se lo ha lasciato lui.
            Arrival::Stash { .. } | Arrival::Unknown => return Ok(false),
        };
        let Comparison { added, removed, .. } = compare(git, repository, "HEAD", &other).await?;
        names.extend(added.into_iter().chain(removed));
    }
    let Some(mut taken) = Places::of(&names).taken_in(repository.root()) else {
        return Ok(false);
    };
    if !taken.is_empty() {
        let tracked = git.reading(repository, "ls-files", ["-z"]).output().await?;
        let tracked = String::from_utf8_lossy(&tracked);
        let tracked: BTreeSet<_> = tracked.split_terminator('\0').map(folded).collect();
        taken.retain(|place| !is_known(&tracked, &folded(place)));
    }
    Ok(taken.is_empty())
}

/// Vero per un file registrato, o per una cartella che ne contiene.
fn is_known(tracked: &BTreeSet<String>, place: &str) -> bool {
    let inside = format!("{place}/");
    let mut after = tracked.range(inside.clone()..);
    tracked.contains(place) || after.next().is_some_and(|name| name.starts_with(&inside))
}

/// Posti in cui può arrivare un file: una cartella qualsiasi fra quelle in gioco, seguita dalla parte finale
/// del nome.
#[derive(Debug)]
struct Places<'a> {
    names: &'a BTreeSet<String>,
    folders: BTreeSet<&'a str>,
    endings: Endings,
}

/// Parti finali dei nomi, una cartella alla volta.
#[derive(Debug, Default)]
struct Endings {
    is_file: bool,
    inside: HashMap<String, Endings>,
}

impl<'a> Places<'a> {
    fn of(names: &'a BTreeSet<String>) -> Self {
        let mut folders = BTreeSet::from([""]);
        let mut endings = Endings::default();
        for name in names {
            let slashes = name.match_indices('/').map(|(at, _)| at);
            folders.extend(slashes.clone().map(|end| &name[..end]));
            for start in [0].into_iter().chain(slashes.map(|at| at + 1)) {
                endings.add(&name[start..]);
            }
        }
        Self {
            names,
            folders,
            endings,
        }
    }

    /// Quelli in cui c'è già qualcosa. I nomi dei due branch non contano: se un file verrebbe sovrascritto lì,
    /// se ne accorge già `find_overwritten`. Niente se le cartelle sono troppe.
    fn taken_in(&self, root: &Path) -> Option<Vec<String>> {
        let mut taken = Vec::new();
        let mut left = MOST_FOLDERS;
        for folder in &self.folders {
            self.endings.look(root, folder, &mut left, &mut taken)?;
        }
        taken.retain(|place| !self.names.contains(place));
        Some(taken)
    }
}

impl Endings {
    fn add(&mut self, ending: &str) {
        let end = ending.split('/').fold(self, |place, part| {
            place.inside.entry(folded(part)).or_default()
        });
        end.is_file = true;
    }

    fn look(
        &self,
        root: &Path,
        folder: &str,
        left: &mut usize,
        taken: &mut Vec<String>,
    ) -> Option<()> {
        *left = left.checked_sub(1)?;
        // Se la cartella non c'è ancora, non c'è nulla da coprire.
        let entries = root.join(folder).read_dir().into_iter().flatten().flatten();
        for entry in entries {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some(ending) = self.inside.get(&folded(&name)) else {
                continue;
            };
            let place = match folder {
                "" => name.into_owned(),
                folder => format!("{folder}/{name}"),
            };
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder && !ending.inside.is_empty() {
                ending.look(root, &place, left, taken)?;
            }
            // Anche un file dove servirebbe una cartella.
            if ending.is_file || !is_folder {
                taken.push(place);
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::Places;

    #[test]
    fn a_file_can_arrive_wherever_a_folder_may_have_moved() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        for name in [
            "new/secret.env",
            "new/deep/secret.env",
            "other/secret.env",
            "new/notes.txt",
            "deep",
        ] {
            let file = root.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        let taken = |names: &[&str]| {
            let names = names.iter().map(|name| (*name).to_owned()).collect();
            let mut taken = Places::of(&names).taken_in(root).unwrap();
            taken.sort();
            taken
        };
        assert_eq!(
            taken(&["old/secret.env", "new/one.txt"]),
            ["new/secret.env"]
        );
        assert_eq!(
            taken(&["old/deep/secret.env", "new/one.txt"]),
            ["deep", "new/deep/secret.env", "new/secret.env"]
        );
        // Lì arriverebbe comunque, e se ne accorge chi cerca i file sovrascritti.
        assert_eq!(taken(&["new/secret.env"]), [""; 0]);
        assert_eq!(taken(&["old/readme.txt", "new/one.txt"]), [""; 0]);
    }
}
