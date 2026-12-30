//! Cambiare tanti riferimenti insieme: o tutti o nessuno. Se uno non si può scrivere, gli altri sì.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::ChangingGit;

const COMMAND: &str = "update-ref";

/// Se ne falliscono così tanti il motivo vale per tutti: per esempio il disco è pieno.
const MOST_FAILURES: usize = 32;

/// Che cosa cambia di un riferimento, indicato con il nome completo. Dice anche che cosa ci si aspetta di trovare: ciò
/// che intanto ha scritto qualcun altro, o che per il disco è lo stesso file di un altro, non si tocca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReferenceChange {
    Create {
        name: String,
        to: ObjectId,
    },
    Move {
        name: String,
        from: ObjectId,
        to: ObjectId,
    },
    /// Qualunque cosa contenga.
    Remove {
        name: String,
    },
}

impl ReferenceChange {
    pub fn name(&self) -> &str {
        match self {
            Self::Create { name, .. } | Self::Move { name, .. } | Self::Remove { name } => name,
        }
    }

    /// Uno che è solo il nome di un altro si cambia lui, e non l'altro.
    fn write(&self, input: &mut Vec<u8>) {
        input.extend(b"option no-deref\0");
        let line = match self {
            Self::Create { name, to } => format!("create {name}\0{to}\0"),
            Self::Move { name, from, to } => format!("update {name}\0{to}\0{from}\0"),
            Self::Remove { name } => format!("delete {name}\0\0"),
        };
        input.extend(line.bytes());
    }
}

/// Quelli che non si sono potuti cambiare, e perché.
#[derive(Debug, Default)]
pub(crate) struct Unchanged {
    pub changes: Vec<ReferenceChange>,
    /// Il motivo dell'ultimo.
    pub reason: Option<GitError>,
}

/// `why` finisce nella storia di ogni riferimento.
pub(crate) async fn change_references(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    why: &str,
    changes: Vec<ReferenceChange>,
) -> Unchanged {
    let mut unchanged = Unchanged::default();
    let mut waiting = vec![changes];
    while let Some(mut group) = waiting.pop() {
        if group.is_empty() {
            continue;
        }
        if unchanged.changes.len() >= MOST_FAILURES {
            unchanged.changes.append(&mut group);
            continue;
        }
        let Err(error) = change_together(git, repository, why, &group).await else {
            continue;
        };
        // Da qui si cerca quale: di solito è uno solo.
        if group.len() > 1 {
            let second = group.split_off(group.len() / 2);
            waiting.push(second);
            waiting.push(group);
            continue;
        }
        tracing::warn!(%error, name = group[0].name(), "a reference stays as it was");
        unchanged.changes.append(&mut group);
        unchanged.reason = Some(error);
    }
    unchanged
}

async fn change_together(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    why: &str,
    changes: &[ReferenceChange],
) -> Result<(), GitError> {
    let mut input = Vec::new();
    for change in changes {
        change.write(&mut input);
    }
    let arguments = ["--no-deref", "-m", why, "-z", "--stdin"];
    let change = git.change(repository, COMMAND, arguments).about(input);
    // Intanto può essere in corso un commit: qui il suo stage non serve.
    change.without_stage().run().await.map(drop)
}
