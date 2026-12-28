//! Uscita da un rebase fermo a metà.

use talea_core::{ChosenFiles, Head, RepositoryLayout, RepositoryPath};

use crate::authorship::same_as_staged;
use crate::error::GitError;
use crate::hidden_files::read_skipped_in;
use crate::rewrite::Rewrite;
use crate::runner::ChangingGit;
use crate::stage::one_per_field;
use crate::staged_file::StagedFiles;

/// Torna da dove era partito un rebase fermo a metà. Non sovrascrive nulla: se un file che dovrebbe cambiare è stato
/// modificato, o ce n'è uno nuovo al suo posto, resta tutto dov'è. `git rebase --abort` invece non guarda.
///
/// Per git il rebase è ancora in corso: poi serve [`crate::forget_paused`].
pub async fn leave_rebase(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    start: &Head,
) -> Result<Rewrite, GitError> {
    let left = go_back(git, repository, start).await?;
    let Rewrite::Blocked { files } = &left else {
        return Ok(left);
    };
    // Di un file nascosto con `--skip-worktree` git non ricorda quando lo ha scritto, e lo crede modificato anche se
    // non lo è.
    let hidden = find_unchanged_hidden(git, repository, files).await?;
    let Ok(hidden) = ChosenFiles::try_from(hidden) else {
        return Ok(left);
    };
    mark(git, repository, "--no-skip-worktree", &hidden).await?;
    let left = go_back(git, repository, start).await;
    let staged = StagedFiles::read(git.reader(), repository, &hidden).await?;
    let present = hidden.iter().filter(|path| staged.contains(path));
    if let Ok(present) = ChosenFiles::try_from(present.cloned().collect::<Vec<_>>()) {
        mark(git, repository, "--skip-worktree", &present).await?;
    }
    left
}

async fn find_unchanged_hidden(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &[String],
) -> Result<Vec<RepositoryPath>, GitError> {
    let stage = repository.git_dir().join("index");
    let names: Vec<_> = files.iter().map(String::as_str).collect();
    let skipped = read_skipped_in(git.reader(), repository, &stage, &names).await?;
    let skipped = skipped.into_iter().filter_map(RepositoryPath::parse);
    let same = same_as_staged(git, repository, skipped.collect()).await?;
    Ok(same.into_iter().collect())
}

async fn mark(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    flag: &str,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    let change = git.change(repository, "update-index", [flag, "-z", "--stdin"]);
    change
        .about(one_per_field(files.iter()))
        .run()
        .await
        .map(drop)
}

async fn go_back(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    start: &Head,
) -> Result<Rewrite, GitError> {
    // `git switch` si rifiuta, finché c'è un rebase.
    const COMMAND: &str = "checkout";
    // Il branch era già di questa cartella: può averlo aperto intanto anche un'altra, e non deve impedire di tornarci.
    let options = [
        "--quiet",
        "--no-overwrite-ignore",
        "--ignore-other-worktrees",
    ];
    let mut arguments: Vec<_> = options.map(str::to_owned).into();
    match start {
        Head::Branch { name, .. } | Head::Unborn { name } => arguments.push(name.clone()),
        Head::Detached { commit } => {
            arguments.extend(["--detach".to_owned(), commit.to_string()]);
        }
    }
    arguments.push("--".to_owned());
    let change = git.change(repository, COMMAND, arguments);
    // Nemmeno abbandonando dal terminale partono.
    Rewrite::read(change.without_hooks().answer().await?, COMMAND)
}
