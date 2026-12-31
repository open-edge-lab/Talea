//! Commit che si riapplicano altrove: rebase, copia di un commit e commit contrario.

use talea_core::{CommitId, RepositoryLayout};

use crate::discard::is_stage_empty;
use crate::error::GitError;
use crate::resume::forget_leftovers;
use crate::rewrite::Rewrite;
use crate::runner::ChangingGit;

const REBASE: &str = "rebase";

/// Quali commit del branch corrente riapplicare.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Replaying {
    /// Solo quelli che vengono dopo questo. Se manca, quelli che non ci sono dove si va.
    pub after: Option<CommitId>,
    /// Vero per conservare anche i commit di unione, che di solito si appiattiscono.
    pub keeps_merges: bool,
}

/// Riapplica su un altro commit quelli del branch corrente.
pub async fn rebase(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    onto: CommitId,
    replaying: Replaying,
) -> Result<Rewrite, GitError> {
    let fixed = [
        // Le modifiche locali le mette da parte Talea: così valgono anche per i file nuovi.
        "--no-autostash",
        // Anche se la configurazione vorrebbe le patch (`rebase.backend=apply`): con quelle git, saltando un commit,
        // toglie anche ciò che l'utente sta mettendo in stage, e dei conflitti si sa meno.
        "--merge",
    ];
    let mut arguments: Vec<_> = fixed.map(str::to_owned).into();
    if replaying.keeps_merges {
        arguments.push("--rebase-merges".to_owned());
    }
    arguments.extend(match replaying.after {
        Some(after) => vec!["--onto".to_owned(), onto.to_string(), after.to_string()],
        None => vec![onto.to_string()],
    });
    let change = git
        .change(repository, REBASE, arguments)
        .leaving_nested_alone()
        .following_folders();
    let answer = change.answer().await?;
    if answer.stderr.contains("hook refused to rebase") {
        return Ok(answer.into_refusal());
    }
    Rewrite::read(answer, REBASE)
}

/// Che cosa creare a partire da un commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// Un commit con le stesse modifiche.
    Copy,
    /// Un commit che le toglie.
    Opposite,
}

/// Applica le modifiche di un commit al branch corrente. Di un'unione valgono quelle che ha portato nel
/// suo branch, le stesse che si vedono aprendola.
pub async fn pick(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: CommitId,
    is_merge: bool,
    pick: Pick,
) -> Result<Rewrite, GitError> {
    let command = match pick {
        Pick::Copy => "cherry-pick",
        Pick::Opposite => "revert",
    };
    let options = [
        (pick == Pick::Opposite, "--no-edit"),
        (is_merge, "--mainline=1"),
    ];
    let options = options.into_iter().filter(|(is_needed, _)| *is_needed);
    let arguments = options.map(|(_, option)| option.to_owned());
    let arguments = arguments.chain([commit.to_string()]);
    let change = git
        .change(repository, command, arguments)
        .leaving_nested_alone()
        .following_folders();
    let answer = change.answer().await?;
    if answer.is_unexplained() && is_stage_empty(git.reader(), repository).await {
        // Il branch contiene già quelle modifiche. Git aspetta di sapere che cosa fare di un commit vuoto:
        // niente.
        if pick == Pick::Copy {
            git.change(repository, command, ["--quit"]).run().await?;
        }
        forget_leftovers(git, repository).await?;
        return Ok(Rewrite::Nothing);
    }
    Rewrite::read(answer, command)
}
