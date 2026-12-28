//! File di cui l'utente ha nascosto le modifiche a git.

use std::collections::BTreeSet;
use std::path::Path;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;

/// File di cui si è chiesto a git di non guardare le modifiche, con `git update-index --assume-unchanged` o
/// `--skip-worktree`. Con uno sparse checkout sono anche quelli che non ci sono.
pub async fn read_hidden(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<String>, GitError> {
    let reading = git.reading(repository, LIST, OPTIONS);
    let output = reading.output().await?;
    let is_hidden = |tag: &str| {
        let is_unchanged = tag.starts_with(|tag: char| tag.is_ascii_lowercase());
        is_unchanged || is_skipped(tag)
    };
    Ok(tagged(&output, is_hidden))
}

/// Fra i file indicati di uno stage a parte, quelli che non devono stare nella cartella.
pub(crate) async fn read_skipped_in(
    git: &Git,
    repository: &RepositoryLayout,
    stage: &Path,
    names: &[&str],
) -> Result<BTreeSet<String>, GitError> {
    let arguments = OPTIONS.iter().chain(&["--"]);
    let reading = git.reading(repository, LIST, arguments).among(names);
    let output = reading.with_stage(stage).output().await?;
    Ok(tagged(&output, is_skipped))
}

const LIST: &str = "ls-files";
const OPTIONS: [&str; 2] = ["-v", "-z"];

/// Come git segna i file di cui gli si è chiesto di ignorare le modifiche con `--skip-worktree`, o che uno sparse
/// checkout tiene fuori.
fn is_skipped(tag: &str) -> bool {
    tag.eq_ignore_ascii_case("s")
}

/// Per ogni file una lettera, minuscola con `--assume-unchanged`, uno spazio e il nome.
fn tagged<C: FromIterator<String>>(output: &[u8], is_wanted: impl Fn(&str) -> bool) -> C {
    let output = String::from_utf8_lossy(output);
    let files = output.split_terminator('\0');
    let files = files.filter_map(|line| line.split_once(' '));
    let wanted = files.filter(|(tag, _)| is_wanted(tag));
    wanted.map(|(_, path)| path.to_owned()).collect()
}
