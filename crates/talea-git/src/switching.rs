//! Spostamento della cartella di lavoro su un altro branch o commit.

use std::fmt;

use talea_core::{CommitId, Head, ReferenceName, RepositoryLayout};

use crate::error::GitError;
use crate::head::read_head;
use crate::named_references::NamedReference;
use crate::remote_names::refuse_forbidden;
use crate::rewrite::Rewrite;
use crate::runner::{Answer, ChangingGit};

const COMMAND: &str = "switch";

/// Dove spostarsi.
#[derive(Debug, Clone, Copy)]
pub enum Destination<'a> {
    Branch(&'a ReferenceName),
    /// Branch da creare su un commit.
    NewBranch {
        name: &'a ReferenceName,
        start: CommitId,
    },
    /// Branch da creare perché segua quello di un remoto, indicato con il nome completo.
    Tracking {
        name: &'a ReferenceName,
        upstream: &'a str,
    },
    /// Branch da portare su un altro commit. È quello corrente, o uno che nessuna cartella ha aperto.
    Moved {
        name: &'a ReferenceName,
        commit: CommitId,
    },
    /// Commit, senza branch.
    Commit(CommitId),
}

impl Destination<'_> {
    /// Commit a cui porta, anche con il nome completo di un riferimento.
    pub fn start(&self) -> String {
        match self {
            Self::Branch(name) => NamedReference::branch(name),
            Self::NewBranch { start: commit, .. }
            | Self::Moved { commit, .. }
            | Self::Commit(commit) => commit.to_string(),
            Self::Tracking { upstream, .. } => (*upstream).to_owned(),
        }
    }

    fn is_reached_by(&self, head: &Head) -> bool {
        match (self, head) {
            (Self::Commit(wanted), Head::Detached { commit }) => wanted == commit,
            (
                Self::Moved { name, commit },
                Head::Branch {
                    name: current,
                    commit: reached,
                },
            ) => name.to_string() == *current && commit == reached,
            (
                Self::Branch(name) | Self::NewBranch { name, .. } | Self::Tracking { name, .. },
                Head::Branch { name: current, .. },
            ) => name.to_string() == *current,
            _ => false,
        }
    }
}

impl fmt::Display for Destination<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Branch(name)
            | Self::NewBranch { name, .. }
            | Self::Tracking { name, .. }
            | Self::Moved { name, .. } => name.fmt(formatter),
            Self::Commit(commit) => commit.fmt(formatter),
        }
    }
}

pub async fn switch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    destination: Destination<'_>,
) -> Result<Rewrite, GitError> {
    if let Destination::NewBranch { name, .. } | Destination::Tracking { name, .. } = destination {
        refuse_forbidden(name)?;
    }
    let change = git.change(repository, COMMAND, arguments_for(destination));
    explain(change.answer().await?, git, repository, destination).await
}

fn arguments_for(destination: Destination<'_>) -> Vec<String> {
    let arguments = match destination {
        Destination::Branch(name) => vec!["--no-guess".to_owned(), name.to_string()],
        Destination::NewBranch { name, start } => vec![
            "--no-track".to_owned(),
            "--create".to_owned(),
            name.to_string(),
            start.to_string(),
        ],
        Destination::Tracking { name, upstream } => vec![
            "--track".to_owned(),
            "--create".to_owned(),
            name.to_string(),
            upstream.to_owned(),
        ],
        // Conserva le modifiche locali, anche in stage, e si rifiuta se sono d'intralcio.
        Destination::Moved { name, commit } => vec![
            "--no-track".to_owned(),
            "--force-create".to_owned(),
            name.to_string(),
            commit.to_string(),
        ],
        Destination::Commit(commit) => vec!["--detach".to_owned(), commit.to_string()],
    };
    let options = [
        // Senza, git sovrascriverebbe in silenzio i file ignorati, come quelli con le password.
        "--no-overwrite-ignore",
        // Senza, alla fine elencherebbe le modifiche locali: per farlo entra nei repository che si trovano
        // in questo, e avvierebbe i loro programmi.
        "--quiet",
    ];
    let options = options.map(str::to_owned).into_iter();
    options.chain(arguments).collect()
}

async fn explain(
    answer: Answer,
    git: &ChangingGit,
    repository: &RepositoryLayout,
    destination: Destination<'_>,
) -> Result<Rewrite, GitError> {
    if let Destination::NewBranch { name, .. } | Destination::Tracking { name, .. } = destination
        && answer.is_name_taken()
    {
        let name = name.to_string();
        return Err(GitError::NameTaken { name });
    }
    if answer.is_unexplained()
        && destination.is_reached_by(&read_head(git.reader(), repository).await?)
    {
        // Un hook ha risposto con un errore quando git aveva già finito: dal terminale il branch cambia.
        let reason = answer.stderr;
        return Ok(Rewrite::Unsure { reason });
    }
    Rewrite::read(answer, COMMAND)
}

/// Riporta il branch corrente su un commit e svuota lo stage. I file di lavoro restano come sono.
pub async fn reset_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<(), GitError> {
    let arguments = [
        "--quiet".to_owned(),
        "--mixed".to_owned(),
        commit.to_string(),
    ];
    let change = git.change(repository, "reset", arguments);
    change.run().await.map(drop)
}

/// Rimette la testa dov'era, senza toccare stage e file.
pub async fn point_head(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: &Head,
) -> Result<(), GitError> {
    let change = match head {
        Head::Branch { name, .. } | Head::Unborn { name } => {
            let branch = format!("refs/heads/{name}");
            git.change(repository, "symbolic-ref", ["HEAD".to_owned(), branch])
        }
        Head::Detached { commit } => {
            let arguments = [
                "--no-deref".to_owned(),
                "HEAD".to_owned(),
                commit.to_string(),
            ];
            git.change(repository, "update-ref", arguments)
        }
    };
    change.run().await.map(drop)
}
