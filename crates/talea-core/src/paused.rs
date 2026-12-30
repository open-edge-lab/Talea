//! Operazione ferma a metà.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commit_id::CommitId;

/// Operazione che aspetta l'utente, di solito per dei conflitti da risolvere.
///
/// Si legge sempre dal repository: può essere iniziata anche da un altro programma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PausedOperation {
    Merge {
        /// Nome di ciò che si unisce, se git lo ha scritto nel messaggio.
        from: Option<String>,
        commit: CommitId,
    },
    Rebase {
        /// Branch che si sta spostando. Assente se si era su un commit senza branch.
        branch: Option<String>,
        onto: CommitId,
        /// Assente se fra un commit e l'altro, per esempio dopo un comando non riuscito fra i due.
        commit: Option<CommitId>,
        /// Commit che si sta applicando, contando da uno.
        step: u32,
        total: u32,
    },
    CherryPick {
        /// Assente se fra un commit e l'altro: il precedente è concluso e il successivo non è cominciato.
        commit: Option<CommitId>,
        /// Commit che aspettano dopo questo. Più di uno insieme li può copiare solo il terminale.
        remaining: u32,
    },
    Revert {
        commit: Option<CommitId>,
        remaining: u32,
    },
    /// Applicazione di patch ricevute per posta, iniziata dal terminale.
    ApplyPatches {
        /// Patch che si sta applicando, contando da uno.
        step: u32,
        total: u32,
    },
    /// Le modifiche locali, messe da parte per ricevere quelle degli altri, stanno tornando: dove si scontrano l'utente
    /// deve scegliere fra le sue e quelle arrivate.
    WorkReturn {
        /// Finché non ha finito sono anche qui, tutte intere.
        stash: CommitId,
    },
}

impl PausedOperation {
    /// Vero se un commit creato adesso non concluderebbe ciò che è in pausa: fra un commit e l'altro di un
    /// rebase è l'unico modo di correggere qualcosa e andare avanti.
    pub fn allows_commits(&self) -> bool {
        matches!(self, Self::Rebase { commit: None, .. })
    }

    /// Vero se ci si è fermati ancora allo stesso punto. Di un rebase i passi non contano: prima di rifiutarsi git li
    /// conta di nuovo, e può trovarne di più o di meno.
    pub fn is_same_stop(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Rebase {
                    commit: Some(commit),
                    ..
                },
                Self::Rebase {
                    commit: Some(other),
                    ..
                },
            ) => commit == other,
            _ => self == other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PausedOperation;
    use crate::CommitId;

    fn stopped(commit: Option<char>, step: u32, total: u32) -> PausedOperation {
        let named = |digit: char| CommitId::parse(&digit.to_string().repeat(40)).unwrap();
        PausedOperation::Rebase {
            branch: Some("main".to_owned()),
            onto: named('a'),
            commit: commit.map(named),
            step,
            total,
        }
    }

    #[test]
    fn a_stop_is_where_the_commit_is() {
        let here = stopped(Some('1'), 1, 4);
        assert!(here.is_same_stop(&stopped(Some('1'), 1, 3)));
        assert!(!here.is_same_stop(&stopped(Some('2'), 2, 4)));
        // Fra un commit e l'altro restano solo i passi.
        let between = stopped(None, 1, 4);
        assert!(between.is_same_stop(&between));
        assert!(!between.is_same_stop(&stopped(None, 2, 4)));
        assert!(!here.is_same_stop(&between));
    }
}
