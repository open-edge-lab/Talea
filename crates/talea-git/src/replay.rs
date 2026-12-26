//! Commit che si riapplicano altrove: rebase, copia di un commit e commit contrario.

use talea_core::{CommitId, RepositoryLayout};

use crate::discard::is_stage_empty;
use crate::error::GitError;
use crate::resume::forget_leftovers;
use crate::rewrite::Rewrite;
use crate::runner::ChangingGit;

const REBASE: &str = "rebase";

/// Riapplica su un altro commit quelli che ci sono solo nel branch corrente.
pub async fn rebase(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    onto: CommitId,
) -> Result<Rewrite, GitError> {
    // Le modifiche locali le mette da parte Talea: così valgono anche per i file nuovi.
    let arguments = ["--no-autostash".to_owned(), onto.to_string()];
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
