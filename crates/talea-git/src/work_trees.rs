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

/// Vero se per raggiungere `path` si potrebbe contattare un computer diverso da quello di `from`.
///
/// Accade solo su Windows, con percorsi come `\\server\cartella`. Le forme sono molte e Rust non le legge
/// tutte come Windows: due separatori all'inizio, o un `?` dopo il primo, vanno bene solo se si
/// riconosce un disco o lo stesso server. I dischi di rete con una lettera li ha collegati l'utente.
pub fn is_on_another_computer(path: &Path, from: &Path) -> bool {
    let is_special = matches!(
        path.as_os_str().as_encoded_bytes(),
        [b'/' | b'\\', b'/' | b'\\' | b'?', ..]
    );
    if !cfg!(windows) || !is_special {
        return false;
    }
    match prefix_of(path) {
        Some(Prefix::VerbatimDisk(_)) => false,
        Some(Prefix::UNC(server, _) | Prefix::VerbatimUNC(server, _)) => match prefix_of(from) {
            Some(Prefix::UNC(known, _) | Prefix::VerbatimUNC(known, _)) => {
                !known.eq_ignore_ascii_case(server)
            }
            _ => true,
        },
        _ => true,
    }
}

fn prefix_of(path: &Path) -> Option<Prefix<'_>> {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => Some(prefix.kind()),
        _ => None,
    }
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
    use super::is_on_another_computer;

    #[test]
    fn only_other_computers_are_avoided() {
        let elsewhere =
            |path: &str, from: &str| is_on_another_computer(path.as_ref(), from.as_ref());
        let far = [
            "//server/x/.git",
            r"\\server\x\.git",
            r"\/server/x/.git",
            "///server/x/.git",
            "//server//x/.git",
            r"\\server\\x",
            "//server",
            r"\\?\UNC\server\x",
            "//?/UNC/server/x",
            r"\??\UNC\server\x",
            "/??/UNC/server/x",
            r"\\.\UNC\server\x",
            r"\\?\GLOBALROOT\Device\Mup\server\x",
        ];
        for path in far {
            assert!(elsewhere(path, r"C:\work"), "{path}");
        }
        let near = [
            r"D:\other\.git",
            "D:/other/.git",
            r"\\?\D:\other",
            "../x/.git",
            // Creata da WSL.
            "/mnt/c/x/.git",
        ];
        for path in near {
            assert!(!elsewhere(path, r"C:\work"), "{path}");
        }
        assert!(!elsewhere("//Server/x/.git", r"\\server\share\work"));
        assert!(elsewhere("//other/x/.git", r"\\server\share\work"));
    }
}
