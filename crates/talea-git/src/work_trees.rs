//! Cartelle di lavoro che condividono lo stesso repository.

use std::path::{Component, Path, PathBuf, Prefix};

use talea_core::{CommitId, LinkedWorkTree, RepositoryLayout};

use crate::error::GitError;
use crate::runner::Git;

const COMMAND: &str = "worktree";

/// Cartelle di lavoro dello stesso repository. L'elenco è vuoto se quella aperta è l'unica.
///
/// I loro percorsi sono scritti fra i dati di git, quindi li può scegliere chi ha preparato il
/// repository: si confrontano come testo, senza cercarli sul disco.
pub async fn read_work_trees(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<LinkedWorkTree>, GitError> {
    // Quasi sempre non ce ne sono altre, e allora non serve chiederlo a git.
    let linked = linked_paths(repository.common_dir()).await;
    if linked.is_empty() {
        return Ok(Vec::new());
    }
    // Per dire quali si possono eliminare git le cerca tutte, e contatterebbe quel computer.
    let root = repository.root();
    if let Some(path) = linked
        .iter()
        .find(|path| is_on_another_computer(path, root))
    {
        tracing::warn!(path = %path.display(), "a work tree is on another computer: none is listed");
        return Ok(Vec::new());
    }
    let output = git
        .reading(repository, COMMAND, ["list", "--porcelain", "-z"])
        .output()
        .await?;
    let mut work_trees = parse(&String::from_utf8_lossy(&output), root)?;
    if let [_only] = work_trees.as_slice() {
        work_trees.clear();
    }
    Ok(work_trees)
}

/// Percorsi delle cartelle collegate, così come sono scritti fra i dati di git.
async fn linked_paths(common_dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Ok(mut folders) = tokio::fs::read_dir(common_dir.join("worktrees")).await else {
        return paths;
    };
    while let Ok(Some(folder)) = folders.next_entry().await {
        // Una cartella senza questo file è un resto che git ignora.
        if let Ok(path) = tokio::fs::read(folder.path().join("gitdir")).await {
            paths.push(PathBuf::from(String::from_utf8_lossy(&path).trim_end()));
        }
    }
    paths
}

/// Vero se per raggiungere `path` bisogna contattare un computer diverso da quello su cui sta `from`.
///
/// Accade solo su Windows, con percorsi come `\\server\cartella`. I dischi di rete con una lettera li ha
/// collegati l'utente.
fn is_on_another_computer(path: &Path, from: &Path) -> bool {
    let server = |path: &Path| match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::UNC(server, _) | Prefix::VerbatimUNC(server, _) => Some(server.to_owned()),
            Prefix::DeviceNS(device) | Prefix::Verbatim(device) => Some(device.to_owned()),
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) => None,
        },
        _ => None,
    };
    server(path)
        .is_some_and(|other| !server(from).is_some_and(|known| known.eq_ignore_ascii_case(&other)))
}

fn parse(output: &str, current: &Path) -> Result<Vec<LinkedWorkTree>, GitError> {
    // Ogni cartella è un gruppo di righe chiuse da uno zero; i gruppi sono separati da un altro.
    let groups = output.split("\0\0").filter(|group| !group.is_empty());
    groups
        .map(|group| {
            let value = |name: &str| {
                let mut lines = group.split('\0');
                lines.find_map(|line| line.strip_prefix(name))
            };
            let path = value("worktree ").ok_or_else(|| GitError::InvalidOutput {
                command: COMMAND,
                reason: format!("unexpected answer {group:?}"),
            })?;
            // Su Windows git li scrive con `/`: così tornano nella forma del sistema.
            let path: PathBuf = Path::new(path).components().collect();
            let branch = value("branch ").map(|branch| {
                let name = branch.strip_prefix("refs/heads/");
                name.unwrap_or(branch).to_owned()
            });
            Ok(LinkedWorkTree {
                is_current: is_same(&path, current),
                path,
                branch,
                // Un branch senza commit ha un identificatore di soli zeri.
                commit: value("HEAD ")
                    .filter(|commit| commit.bytes().any(|byte| byte != b'0'))
                    .and_then(CommitId::parse),
            })
        })
        .collect()
}

/// Confronta due percorsi senza maiuscole e minuscole dove il sistema di solito le ignora.
fn is_same(first: &Path, second: &Path) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        let lowercase = |path: &Path| path.to_string_lossy().to_lowercase();
        lowercase(first) == lowercase(second)
    } else {
        first == second
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::path::Path;

    use super::is_on_another_computer;

    #[test]
    fn only_other_computers_are_avoided() {
        let elsewhere =
            |path: &str, from: &str| is_on_another_computer(path.as_ref(), from.as_ref());
        for path in [
            "//server/x/.git",
            r"\\server\x\.git",
            r"\\?\UNC\server\x",
            r"\\.\pipe\x",
        ] {
            assert!(elsewhere(path, r"C:\work"), "{path}");
        }
        assert!(!elsewhere(r"D:\other\.git", r"C:\work"));
        assert!(!elsewhere("//Server/x/.git", r"\\server\share\work"));
        assert!(!is_on_another_computer(
            Path::new("../x/.git"),
            Path::new(r"C:\work")
        ));
    }
}
