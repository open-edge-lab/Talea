//! Collegamenti messi al posto dei file in cui git scrive.
//!
//! Il messaggio di un commit, o i movimenti di un branch, git li scrive in file con un nome fisso, seguendo i
//! collegamenti. Chi prepara un archivio può mettere al posto di `MERGE_MSG` un collegamento alla configurazione della
//! shell: copiando un suo commit, il messaggio diventerebbe un elenco di comandi.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use talea_core::{Program, ProgramKind, RepositoryLayout};

use crate::work_file::is_link;

/// Alcuni strumenti danno a più cartelle di lavoro gli stessi dati, collegandoli. In questi git non scrive un testo
/// scelto da altri, e gli hook si guardano a parte.
const SHARED: &[&str] = &[
    "HEAD",
    "annex",
    "branches",
    "config",
    "description",
    "hooks",
    "info",
    "lfs",
    "logs",
    "modules",
    "objects",
    "packed-refs",
    "refs",
    "remotes",
    "rr-cache",
    "shallow",
    "svn",
    "worktrees",
];

/// Cartelle con i file di un'operazione in pausa.
const OF_PAUSED: &[&str] = &["rebase-apply", "rebase-merge", "sequencer"];

/// Quelli che un repository normale non ha mai.
pub fn read_links(repository: &RepositoryLayout) -> Vec<Program> {
    let (own, common) = (repository.git_dir(), repository.common_dir());
    let mut links = Vec::new();
    for folder in [own, common] {
        let entries = links_in(folder).into_iter();
        links.extend(entries.filter(|link| !is_shared(link)));
        links.extend([folder.join("logs/HEAD"), folder.join("logs/refs/stash")]);
    }
    for folder in OF_PAUSED {
        links.extend(links_in(&own.join(folder)));
    }
    links.extend(links_within(&common.join("logs/refs/heads")));
    let named = links.into_iter().filter_map(|link| {
        let target = link.read_link().ok()?;
        let inside = [own, common]
            .into_iter()
            .find_map(|folder| link.strip_prefix(folder).ok())?;
        let name = inside.to_string_lossy().replace('\\', "/");
        Some((name, target.to_string_lossy().into_owned()))
    });
    let named: BTreeMap<_, _> = named.collect();
    let programs = named.into_iter().map(|(name, target)| Program {
        kind: ProgramKind::Setting,
        origin: format!(".git/{name}"),
        command: target,
        version: None,
        is_from_repository: true,
    });
    programs.collect()
}

fn is_shared(link: &Path) -> bool {
    let name = link.file_name().unwrap_or_default().to_string_lossy();
    SHARED.contains(&&*name)
}

fn links_in(folder: &Path) -> Vec<PathBuf> {
    let entries = folder.read_dir().into_iter().flatten().flatten();
    let links = entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_symlink()));
    links.map(|entry| entry.path()).collect()
}

/// Anche nelle cartelle che contiene. Un collegamento non si segue.
fn links_within(folder: &Path) -> Vec<PathBuf> {
    if is_link(folder) {
        return vec![folder.to_owned()];
    }
    let entries = folder.read_dir().into_iter().flatten().flatten();
    let mut links = Vec::new();
    for entry in entries {
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => links.extend(links_within(&entry.path())),
            Ok(kind) if kind.is_symlink() => links.push(entry.path()),
            _ => {}
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use talea_core::RepositoryLayout;

    use super::read_links;

    #[test]
    fn only_links_that_git_would_write_through_are_told() {
        let folder = tempfile::tempdir().unwrap();
        let git_dir = folder.path().join(".git");
        let outside = folder.path().join("outside");
        for name in ["logs/refs/heads/team", "rebase-merge"] {
            std::fs::create_dir_all(git_dir.join(name)).unwrap();
        }
        std::fs::create_dir(&outside).unwrap();
        let repository = RepositoryLayout::WorkTree {
            work_tree: folder.path().to_owned(),
            git_dir: git_dir.clone(),
            common_dir: git_dir.clone(),
        };
        std::fs::write(git_dir.join("MERGE_MSG"), "").unwrap();
        // Quelli di chi ha gli stessi dati in due cartelle.
        for name in ["objects", "hooks", "lfs"] {
            talea_testkit::link_folder(&outside, &git_dir.join(name));
        }
        assert_eq!(read_links(&repository), []);
        let links = [
            "COMMIT_EDITMSG",
            "logs/HEAD",
            "logs/refs/heads/main",
            "logs/refs/heads/team/topic",
            "logs/refs/stash",
            "rebase-merge/message",
            "sequencer",
        ];
        for name in links {
            talea_testkit::link_folder(&outside, &git_dir.join(name));
        }
        let found = read_links(&repository);
        let origins: Vec<_> = found.iter().map(|link| link.origin.as_str()).collect();
        assert_eq!(origins, links.map(|name| format!(".git/{name}")));
        assert!(found.iter().all(|link| link.command.ends_with("outside")));
    }
}
