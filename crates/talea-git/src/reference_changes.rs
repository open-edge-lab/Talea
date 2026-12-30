//! Cambiare tanti riferimenti insieme: o tutti o nessuno. Se uno non si può scrivere, gli altri sì.

use std::time::{Duration, Instant};

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::known_references::KnownReferences;
use crate::object_id::ObjectId;
use crate::runner::ChangingGit;

const COMMAND: &str = "update-ref";

/// Se dopo tanto continuano a fallire il motivo vale per tutti, per esempio il disco è pieno: gli altri aspettano.
const TIME_FOR_FAILURES: Duration = Duration::from_secs(10);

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

    /// Dove ci si aspetta di trovarlo.
    pub fn from(&self) -> Option<ObjectId> {
        match self {
            Self::Move { from, .. } => Some(*from),
            Self::Create { .. } | Self::Remove { .. } => None,
        }
    }

    /// Dove deve portare. Niente se va tolto.
    pub fn to(&self) -> Option<ObjectId> {
        match self {
            Self::Create { to, .. } | Self::Move { to, .. } => Some(*to),
            Self::Remove { .. } => None,
        }
    }

    fn is_done(&self, known: &KnownReferences) -> bool {
        known.get(self.name()) == self.to()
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

/// Quelli rimasti come prima.
#[derive(Debug, Default)]
pub(crate) struct Unchanged {
    pub failed: Vec<ReferenceChange>,
    /// Non ci si è nemmeno provato: ne fallivano troppi altri.
    pub untried: Vec<ReferenceChange>,
}

impl Unchanged {
    pub fn all(&self) -> impl Iterator<Item = &ReferenceChange> {
        self.failed.iter().chain(&self.untried)
    }

    pub fn join(&mut self, others: Self) {
        self.failed.extend(others.failed);
        self.untried.extend(others.untried);
    }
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
    let mut since = None;
    while let Some(mut group) = waiting.pop() {
        if group.is_empty() {
            continue;
        }
        if since.is_some_and(|since: Instant| since.elapsed() > TIME_FOR_FAILURES) {
            unchanged.untried.append(&mut group);
            continue;
        }
        let Err(error) = change_together(git, repository, why, &group).await else {
            continue;
        };
        since.get_or_insert_with(Instant::now);
        if !is_from_the_start(&error) {
            drop_done(git, repository, &mut group).await;
        }
        let blamed = match group.len() {
            0 => continue,
            1 => Some(0),
            _ => find_blamed(&error, &group),
        };
        let Some(blamed) = blamed else {
            let second = group.split_off(group.len() / 2);
            waiting.push(second);
            waiting.push(group);
            continue;
        };
        let failed = group.remove(blamed);
        tracing::warn!(%error, name = failed.name(), "a reference stays as it was");
        unchanged.failed.push(failed);
        waiting.push(group);
    }
    unchanged
}

/// Prima di cambiare qualcosa git prenota tutti i nomi.
const NOT_RESERVED: &str = "cannot lock ref '";
/// Poi li scrive uno per uno, ognuno con la sua storia.
const NOT_WRITTEN: &str = "cannot update the ref '";

/// Vero se si è fermato prima di cambiare qualcosa.
fn is_from_the_start(error: &GitError) -> bool {
    matches!(error, GitError::Failed { stderr, .. } if stderr.contains(NOT_RESERVED))
}

/// Toglie dal gruppo quelli che git ha cambiato prima di fermarsi: riprovandoci, si lamenterebbe di loro.
async fn drop_done(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    group: &mut Vec<ReferenceChange>,
) {
    match KnownReferences::read(git.reader(), repository, &["refs/"]).await {
        Ok(known) => group.retain(|change| !change.is_done(&known)),
        Err(error) => tracing::warn!(%error, "it is not known which references have changed"),
    }
}

/// Quello di cui si lamenta git, senza dover cercare a metà. Se non si capisce non importa.
fn find_blamed(error: &GitError, group: &[ReferenceChange]) -> Option<usize> {
    let GitError::Failed { stderr, .. } = error else {
        return None;
    };
    let complaints = [NOT_RESERVED, NOT_WRITTEN];
    let mut complaints = complaints
        .iter()
        .filter_map(|start| stderr.split_once(start));
    let (_, complaint) = complaints.next()?;
    group.iter().position(|change| {
        // Un nome non contiene i due punti, ma un apostrofo sì.
        let rest = complaint.strip_prefix(change.name());
        rest.is_some_and(|rest| rest.starts_with("':"))
    })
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
