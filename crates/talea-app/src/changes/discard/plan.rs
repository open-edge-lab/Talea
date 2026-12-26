//! Che cosa comporta uno scarto, deciso prima di toccare qualsiasi cosa.

use std::collections::BTreeSet;

use talea_core::{ChangeKind, ChosenFiles, FileChange, WorkTreeStatus};

/// File coinvolti in uno scarto, per nome.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct DiscardPlan<'a> {
    /// Nessun commit li contiene: solo il cestino li può restituire.
    pub new: BTreeSet<&'a str>,
    /// Fra i nuovi, quelli di cui lo stage conosce già il nome.
    pub announced: BTreeSet<&'a str>,
    /// Git ne riscrive il contenuto, che è ancora un file.
    pub changed: BTreeSet<&'a str>,
    /// Git li rimette dove ora non ci sono, o c'è altro.
    pub missing: BTreeSet<&'a str>,
}

impl<'a> DiscardPlan<'a> {
    /// Scarto di alcune modifiche che non sono in stage. Il rifiuto è il nome di un file che non ne ha.
    pub fn of_files(status: &'a WorkTreeStatus, chosen: &'a ChosenFiles) -> Result<Self, &'a str> {
        let untracked = names(&status.untracked);
        let mut plan = Self::default();
        for name in chosen.names() {
            let change = status
                .unstaged
                .iter()
                .find(|file| file.path == name || previous_name(file) == Some(name));
            if let Some(change) = change {
                plan.add(change);
            } else if untracked.contains(name) {
                plan.new.insert(name);
            } else {
                return Err(name);
            }
        }
        Ok(plan)
    }

    /// Ritorno di tutto all'ultimo commit.
    pub fn of_everything(status: &'a WorkTreeStatus) -> Self {
        let mut plan = Self::of_tracked(status);
        plan.new.extend(names(&status.untracked));
        plan
    }

    /// Ritorno all'ultimo commit di tutto ciò che git conosce.
    pub fn of_tracked(status: &'a WorkTreeStatus) -> Self {
        let mut plan = Self::default();
        for change in status.staged.iter().chain(&status.unstaged) {
            plan.add(change);
        }
        plan
    }

    /// Tutti i nomi, una volta sola.
    pub fn files(&self) -> BTreeSet<&'a str> {
        let rewritten = self.changed.union(&self.missing);
        self.new.iter().chain(rewritten).copied().collect()
    }

    fn add(&mut self, file: &'a FileChange) {
        let name = file.path.as_str();
        match file.change {
            ChangeKind::Added | ChangeKind::Copied { .. } | ChangeKind::Renamed { .. } => {
                self.new.insert(name);
                self.announced.insert(name);
                self.missing.extend(previous_name(file));
            }
            ChangeKind::Modified => {
                self.changed.insert(name);
            }
            ChangeKind::Deleted | ChangeKind::TypeChanged => {
                self.missing.insert(name);
            }
        }
    }
}

/// Un file rinominato si scarta insieme al suo vecchio nome, che torna al suo posto.
fn previous_name(file: &FileChange) -> Option<&str> {
    match &file.change {
        ChangeKind::Renamed { from } => Some(from),
        _ => None,
    }
}

fn names(files: &[String]) -> BTreeSet<&str> {
    files.iter().map(String::as_str).collect()
}

#[cfg(test)]
mod tests {
    use talea_core::{ChangeKind, ChosenFiles, FileChange, Head, RepositoryPath, WorkTreeStatus};

    use super::DiscardPlan;

    fn status(staged: &[(&str, ChangeKind)], unstaged: &[(&str, ChangeKind)]) -> WorkTreeStatus {
        let list = |changes: &[(&str, ChangeKind)]| {
            let changes = changes.iter().cloned();
            let changes = changes.map(|(path, change)| FileChange {
                path: path.to_owned(),
                change,
            });
            changes.collect()
        };
        WorkTreeStatus {
            head: Head::Unborn {
                name: "main".to_owned(),
            },
            upstream: None,
            stash_count: 0,
            paused: None,
            staged: list(staged),
            unstaged: list(unstaged),
            untracked: vec!["untracked".to_owned()],
            conflicted: Vec::new(),
            resolved: Vec::new(),
        }
    }

    fn chosen(names: &[&str]) -> ChosenFiles {
        let files = names.iter().map(|name| RepositoryPath::parse(*name));
        let files: Option<Vec<_>> = files.collect();
        ChosenFiles::try_from(files.unwrap()).unwrap()
    }

    fn renamed(from: &str) -> ChangeKind {
        let from = from.to_owned();
        ChangeKind::Renamed { from }
    }

    #[test]
    fn a_renamed_file_goes_away_and_the_old_one_comes_back() {
        let status = status(
            &[("staged", ChangeKind::Modified)],
            &[
                ("new", renamed("old")),
                ("modified", ChangeKind::Modified),
                ("deleted", ChangeKind::Deleted),
            ],
        );
        for name in ["new", "old"] {
            let chosen = chosen(&[name]);
            let plan = DiscardPlan::of_files(&status, &chosen).unwrap();
            assert_eq!(plan.new, ["new"].into());
            assert_eq!(plan.announced, ["new"].into());
            assert_eq!(plan.missing, ["old"].into());
            assert_eq!(plan.files(), ["new", "old"].into());
        }
        let chosen_files = chosen(&["modified", "deleted", "untracked"]);
        let plan = DiscardPlan::of_files(&status, &chosen_files).unwrap();
        assert_eq!(plan.changed, ["modified"].into());
        assert_eq!(plan.missing, ["deleted"].into());
        assert_eq!(plan.new, ["untracked"].into());
        // Ciò che è solo in stage non si scarta per sbaglio.
        let refused = chosen(&["modified", "staged"]);
        assert_eq!(DiscardPlan::of_files(&status, &refused), Err("staged"));
    }

    #[test]
    fn everything_includes_what_is_staged() {
        let status = status(
            &[
                ("moved", renamed("before")),
                ("added", ChangeKind::Added),
                ("both", ChangeKind::Modified),
            ],
            &[
                ("added", ChangeKind::Modified),
                ("both", ChangeKind::Deleted),
            ],
        );
        let plan = DiscardPlan::of_everything(&status);
        assert_eq!(plan.new, ["added", "moved", "untracked"].into());
        assert_eq!(plan.missing, ["before", "both"].into());
        assert_eq!(
            plan.files(),
            ["added", "before", "both", "moved", "untracked"].into()
        );
    }
}
