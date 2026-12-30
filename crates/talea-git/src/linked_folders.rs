//! Aggiunta e rimozione di cartelle di lavoro collegate allo stesso repository.

use std::ffi::OsString;
use std::path::Path;

use talea_core::{RepositoryLayout, RepositoryPath, WorkTreeStatus};

use crate::discover::discover_repository;
use crate::error::GitError;
use crate::hashing::{Purpose, hash_as_registered};
use crate::hidden_files::read_hidden;
use crate::remote_names::refuse_forbidden;
use crate::runner::{ChangingGit, Git};
use crate::staged_file::read_entries;
use crate::status::read_status;
use crate::switching::Destination;
use crate::work_file::is_work_file;

const COMMAND: &str = "worktree";

/// Crea una cartella di lavoro su un branch o un commit. `folder` è un percorso completo, che ancora non
/// esiste o porta a una cartella vuota.
pub async fn add_work_tree(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    folder: &Path,
    destination: Destination<'_>,
) -> Result<(), GitError> {
    if let Destination::NewBranch { name, .. } | Destination::Tracking { name, .. } = destination {
        refuse_forbidden(name)?;
    }
    let (options, start) = match destination {
        Destination::Branch(name) | Destination::Moved { name, .. } => (vec![], name.to_string()),
        Destination::Commit(commit) => (vec!["--detach"], commit.to_string()),
        Destination::NewBranch { name, start } => {
            (vec!["--no-track", "-b", name.as_str()], start.to_string())
        }
        Destination::Tracking { name, upstream } => {
            (vec!["--track", "-b", name.as_str()], upstream.to_owned())
        }
    };
    git.beware_of_new_folder();
    let link = folder.join(".git");
    let was_there = link.exists();
    let arguments = ["add"].into_iter().chain(options).map(OsString::from);
    let arguments = arguments.chain([folder.into(), start.clone().into()]);
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    // Se non riesce git toglie la cartella. Se c'è, a rispondere con un errore è stato un hook, alla fine.
    let is_new = !was_there && link.is_file();
    if answer.exit_code == Some(0) || (answer.is_unexplained() && is_new) {
        return Ok(());
    }
    let says = |text: &str| answer.stderr.contains(text);
    Err(
        if says("already checked out at") || says("already used by worktree") {
            GitError::BranchInUse { name: start }
        } else if says("a branch named") || says("cannot create") {
            GitError::NameTaken {
                name: destination.to_string(),
            }
        } else if says("already exists") {
            GitError::FolderNotEmpty {
                folder: folder.to_owned(),
            }
        } else {
            answer.into_failure(COMMAND)
        },
    )
}

/// Elimina una cartella di lavoro. Si rifiuta se contiene modifiche, o se non è di questo repository. `reader`
/// ne legge lo stato: ha una configurazione sua, e i filtri devono essere spenti se l'utente non la conosce.
///
/// `git worktree remove` da solo non basta. Su Windows le versioni meno recenti seguono le giunzioni, come
/// quelle che si trovano in `node_modules`, ed eliminano i file a cui portano. E se un file è in uso si
/// ferma a metà.
pub async fn remove_work_tree(
    git: &ChangingGit,
    reader: &Git,
    repository: &RepositoryLayout,
    folder: &Path,
) -> Result<(), GitError> {
    // Una cartella che non c'è già più va solo dimenticata.
    if folder.exists() {
        let linked = discover_repository(reader, folder).await?;
        let has_another_owner = linked.common_dir() != repository.common_dir();
        if has_another_owner || !same_folder(linked.root(), folder) {
            let directory = folder.to_owned();
            return Err(GitError::NotARepository { directory });
        }
        if !is_refused_by_git(reader, &linked).await? {
            let status = read_status(reader, &linked).await?;
            if has_changes(&status) || has_hidden_changes(reader, &linked).await? {
                let folder = folder.to_owned();
                return Err(GitError::WorkTreeHasChanges { folder });
            }
            remove_folder(folder)?;
        }
    }
    let arguments = [OsString::from("remove"), folder.into()];
    git.change(repository, COMMAND, arguments)
        .run()
        .await
        .map(drop)
}

/// Vero per ciò che git non elimina in nessun caso: una cartella bloccata dall'utente, o con dei submodule.
async fn is_refused_by_git(git: &Git, linked: &RepositoryLayout) -> Result<bool, GitError> {
    const SUBMODULE: &[u8] = b"160000 ";
    if linked.git_dir().join("locked").exists() {
        return Ok(true);
    }
    let entries = git.reading(linked, "ls-files", ["--stage", "-z"]);
    let entries = entries.output().await?;
    let mut entries = entries.split(|byte| *byte == 0);
    Ok(entries.any(|entry| entry.starts_with(SUBMODULE)))
}

fn has_changes(status: &WorkTreeStatus) -> bool {
    let is_clean = status.paused.is_none()
        && status.staged.is_empty()
        && status.unstaged.is_empty()
        && status.untracked.is_empty()
        && status.conflicted.is_empty();
    !is_clean
}

/// Vero se è cambiato uno dei file di cui si è chiesto a git di non guardare le modifiche.
async fn has_hidden_changes(git: &Git, linked: &RepositoryLayout) -> Result<bool, GitError> {
    let hidden = read_hidden(git, linked).await?;
    let hidden = hidden.into_iter().filter_map(RepositoryPath::parse);
    let present: Vec<_> = hidden.filter(|path| is_work_file(linked, path)).collect();
    if present.is_empty() {
        return Ok(false);
    }
    let names: Vec<_> = present.iter().map(ToString::to_string).collect();
    let contents = hash_as_registered(git, linked, &names, Purpose::Recognise).await?;
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let staged = read_entries(git, linked, "--stage", &names).await?;
    let mut found = names.iter().zip(contents);
    Ok(!found.all(|(name, content)| {
        let entries = staged.get(*name).map(Vec::as_slice);
        matches!(entries, Some([entry]) if entry.object == content)
    }))
}

/// File di una cartella collegata che nessun commit contiene, compresi quelli ignorati. Di una cartella tutta
/// nuova c'è solo il nome.
pub async fn read_unregistered(git: &Git, folder: &Path) -> Result<Vec<String>, GitError> {
    let linked = discover_repository(git, folder).await?;
    let options = ["--others", "--directory", "--no-empty-directory", "-z"];
    let output = git.reading(&linked, "ls-files", options).output().await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}

/// Tutta o niente: prima cambia nome, e se un file è in uso non riesce. I collegamenti si tolgono senza
/// seguirli.
fn remove_folder(folder: &Path) -> Result<(), GitError> {
    let mut name = folder.file_name().unwrap_or_default().to_owned();
    name.push(format!(".removed-{}", std::process::id()));
    let leaving = folder.with_file_name(name);
    std::fs::rename(folder, &leaving).map_err(|error| GitError::file(folder, error))?;
    std::fs::remove_dir_all(&leaving).map_err(|error| GitError::file(&leaving, error))
}

fn same_folder(one: &Path, other: &Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}
