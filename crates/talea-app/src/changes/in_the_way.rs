//! Quali modifiche locali mettere da parte perché un'operazione possa partire. Le altre restano dove sono: meno file si
//! toccano, meno se ne devono rimettere, e un programma che li osserva non ricomincia da capo.

use std::collections::BTreeSet;

use talea_core::{ChangeKind, ChosenFiles, OperationError, RepositoryLayout, WorkTreeStatus};
use talea_git::{Arrival, find_overwritten, read_arriving, read_status};

use super::ChangeTurn;
use super::local_work::{ChangedFiles, choose};
use super::merge_obstacles::MergeReach;
use super::parking::{LocalChanges, Parked, Reason};
use super::unregistered::{keep_unregistered_changing, telling_of_copies};

/// Che cosa fare delle modifiche locali.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetAside {
    /// Restano dove sono. Se sono d'intralcio l'operazione non parte.
    Nothing,
    /// Si mettono da parte solo quelle d'intralcio.
    InTheWay,
    Everything,
}

impl From<LocalChanges> for SetAside {
    fn from(local_changes: LocalChanges) -> Self {
        match local_changes {
            LocalChanges::Keep => Self::Nothing,
            LocalChanges::PutAside => Self::Everything,
        }
    }
}

/// Ciò che un'operazione porterà, e i file che cambierà se è un'unione.
#[derive(Debug, Clone, Copy)]
pub struct Needs<'a> {
    pub arrivals: &'a [Arrival],
    pub merge: Option<&'a MergeReach>,
}

/// La cartella un attimo prima di cominciare.
#[derive(Debug)]
pub struct Ground {
    pub before: WorkTreeStatus,
    pub parked: Option<Parked>,
    /// File per cui non si può cominciare.
    pub in_the_way: Vec<String>,
}

impl Ground {
    /// Mette da parte le modifiche, e guarda di nuovo che cosa impedisce di cominciare.
    pub async fn cleared(
        self,
        turn: &ChangeTurn,
        needs: Needs<'_>,
        aside: SetAside,
        reason: Reason,
    ) -> Result<Self, OperationError> {
        // In un'allocazione a sé: è grande.
        let clearing = Box::pin(self.clear(turn, needs, aside, reason));
        telling_of_copies(turn, clearing).await
    }

    async fn clear(
        self,
        turn: &ChangeTurn,
        needs: Needs<'_>,
        aside: SetAside,
        reason: Reason,
    ) -> Result<Self, OperationError> {
        let found = self.with_obstacles_to(turn.layout(), needs.merge);
        let status = &found.before;
        let files = match aside {
            // Senza un commit non c'è uno stash in cui metterle.
            _ if status.head.commit().is_none() && aside != SetAside::Everything => None,
            SetAside::Nothing => None,
            SetAside::InTheWay => {
                find_in_the_way(turn, status, needs.arrivals, &found.in_the_way).await?
            }
            SetAside::Everything => choose(ChangedFiles::of(status).all())?,
        };
        let copied = match &files {
            Some(files) => keep_unregistered_changing(turn, files, needs.arrivals).await?,
            None => Vec::new(),
        };
        let parked = Parked::put_aside(turn, status, files, Some(reason)).await?;
        let Some(mut parked) = parked else {
            return Ok(found);
        };
        parked.has_copies_of(&copied);
        let (git, layout) = (turn.git().reader(), turn.layout());
        let looked = tokio::try_join!(
            read_status(git, layout),
            // Ciò che è ignorato non si mette da parte, e può trovarsi accanto a ciò che lo è stato.
            find_overwritten(git, layout, needs.arrivals),
        );
        match looked {
            Ok((before, in_the_way)) => {
                let cleared = Self {
                    before,
                    parked: Some(parked),
                    in_the_way,
                };
                Ok(cleared.with_obstacles_to(layout, needs.merge))
            }
            Err(error) => {
                parked.give_back(turn).await?;
                Err(error.into())
            }
        }
    }

    /// Un'unione vuole anche lo stage pulito, e senza modifiche i file che cambierà.
    fn with_obstacles_to(mut self, layout: &RepositoryLayout, merge: Option<&MergeReach>) -> Self {
        if let Some(merge) = merge {
            self.in_the_way
                .extend(merge.obstacles(layout, &self.before));
            self.in_the_way.sort();
            self.in_the_way.dedup();
        }
        self
    }
}

/// Modifiche d'intralcio. `known` sono quelle già trovate: file nuovi che verrebbero sovrascritti, o ciò che
/// impedirebbe un'unione.
async fn find_in_the_way(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    arrivals: &[Arrival],
    known: &[String],
) -> Result<Option<ChosenFiles>, OperationError> {
    let changed = ChangedFiles::of(status);
    let mut chosen: BTreeSet<&str> = known.iter().map(String::as_str).collect();
    let is_rebase = |arrival: &Arrival| matches!(arrival, Arrival::Replay { .. });
    let is_merge =
        |arrival: &Arrival| matches!(arrival, Arrival::Merge { .. } | Arrival::Merged { .. });
    let arriving;
    if arrivals.iter().any(is_rebase) {
        // Un rebase vuole la cartella pulita, anche dove non arriva nulla.
        chosen.extend(&changed.tracked);
    } else if !arrivals.iter().any(is_merge) {
        arriving = read_arriving(turn.git().reader(), turn.layout(), arrivals).await;
        match &arriving {
            Some(arriving) => chosen.extend(arriving.iter().map(String::as_str)),
            // Se non si sa che cosa arriva, può essere d'intralcio tutto.
            None => chosen.extend(&changed.tracked),
        }
    }
    let all = changed.all();
    let mut found = touching(&all, &chosen);
    if !found.is_empty() {
        // Se al ritorno qualcosa si scontra, git dimentica tutto lo stage: ciò che contiene aspetta insieme al resto.
        found.extend(status.staged.iter().map(|file| file.path.as_str()));
    }
    // Una rinomina è una modifica sola, con due nomi.
    for file in status.staged.iter().chain(&status.unstaged) {
        if let ChangeKind::Renamed { from } = &file.change {
            let names = [from.as_str(), &file.path];
            if names.iter().any(|name| found.contains(name)) {
                found.extend(names);
            }
        }
    }
    choose(found)
}

/// Nomi di `all` che sono fra quelli scelti, o che non possono stare insieme a loro: di uno l'altro è una cartella.
fn touching<'a>(all: &BTreeSet<&'a str>, chosen: &BTreeSet<&str>) -> BTreeSet<&'a str> {
    let folders: BTreeSet<_> = chosen.iter().flat_map(|name| folders_of(name)).collect();
    let is_touching = |name: &&&str| {
        chosen.contains(**name)
            || folders.contains(**name)
            || folders_of(name).any(|folder| chosen.contains(folder))
    };
    all.iter().filter(is_touching).copied().collect()
}

fn folders_of(name: &str) -> impl Iterator<Item = &str> {
    name.match_indices('/').map(|(end, _)| &name[..end])
}

#[cfg(test)]
mod tests {
    use super::touching;

    #[test]
    fn a_file_and_a_folder_with_the_same_name_touch_each_other() {
        let all = ["a", "a.txt", "b/c/d", "b/other", "kept"].into();
        let touched = touching(&all, &["a/new", "b/c", "a.t"].into());
        assert_eq!(touched, ["a", "b/c/d"].into());
        assert_eq!(touching(&all, &[].into()), [].into());
    }
}
