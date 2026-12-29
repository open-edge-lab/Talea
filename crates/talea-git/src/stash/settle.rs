//! Conclusione del ritorno di uno stash, quando in alcuni file si scontra con ciò che è arrivato nel frattempo.
//!
//! Git in quel caso si ferma a metà: lascia in stage anche ciò che non c'era, e un file nuovo di cui ne è arrivato un
//! altro con lo stesso nome non lo rimette. Qui si completa il lavoro, e all'utente resta solo da scegliere.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{ChosenFiles, CommitId, RepositoryLayout, RepositoryPath};

use super::content::{Content, TwoVersions};
use crate::authorship::written_from;
use crate::conflicts::show_both;
use crate::error::GitError;
use crate::registered::read_registered;
use crate::runner::{ChangingGit, Git, Reach};
use crate::stage::{stage_files, unstage_files};
use crate::staged_file::{OURS, StagedFile, StagedFiles, THEIRS, read_entries};
use crate::work_file::{WorkFile, is_work_file};

/// Com'è andata a finire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settled {
    /// Vero se di alcuni file bisogna scegliere una versione.
    pub has_conflicts: bool,
    /// Falso se di un file era in stage una versione che non può tornarci: resta solo nello stash.
    pub is_whole: bool,
}

/// Le versioni dei file che uno stash contiene, e quelle arrivate intanto. Vengono solo da commit: si possono leggere
/// anche mentre git lo sta rimettendo.
#[derive(Debug)]
pub struct StashVersions(Content);

impl StashVersions {
    /// `head` è il commit su cui torna.
    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        stash: CommitId,
        head: CommitId,
    ) -> Result<Self, GitError> {
        let content = Content::read(git, repository, stash, &head.to_string()).await?;
        Ok(Self(content))
    }
}

/// Da chiamare dopo che git ha rimesso uno stash, anche se si è fermato per dei conflitti.
pub async fn settle_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    StashVersions(content): &StashVersions,
) -> Result<Settled, GitError> {
    content.write_missing(git, repository).await?;
    content.open_clashes(git, repository).await?;
    let (open, staged) = tokio::try_join!(
        read_entries(git.reader(), repository, "--unmerged", &[]),
        read_staged(git.reader(), repository),
    )?;
    let is_open = |name: &str| open.contains_key(name);
    let returned = content.names().chain(&staged);
    let returned = returned.filter(|name| !is_open(name)).cloned().collect();
    let two_versions = content.merge_two_versions(git.reader(), repository).await?;
    content
        .settle_stage(git, repository, &returned, &staged, &two_versions)
        .await?;
    Ok(Settled {
        has_conflicts: !open.is_empty(),
        is_whole: two_versions.are_whole(),
    })
}

/// Da chiamare quando l'utente ha scelto: risolvendo un conflitto il file finisce in stage per intero, anche se prima
/// non c'era o ce n'era solo una parte. Gli altri file restano come li ha messi. Falso se di qualcuno era in stage una
/// versione che non può tornarci: resta solo nello stash.
pub async fn settle_choices<'a>(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
    resolved: impl IntoIterator<Item = &'a str>,
) -> Result<bool, GitError> {
    let content = Content::read(git.reader(), repository, stash, "HEAD").await?;
    let resolved = resolved.into_iter().map(str::to_owned);
    let returned = resolved.filter(|name| content.contains(name)).collect();
    let (staged, two_versions) = tokio::try_join!(
        read_staged(git.reader(), repository),
        content.merge_two_versions(git.reader(), repository),
    )?;
    content
        .settle_stage(git, repository, &returned, &staged, &two_versions)
        .await?;
    Ok(two_versions.are_whole())
}

impl Content {
    /// Con dei conflitti le versioni meno recenti di git non rimettono i file nuovi.
    async fn write_missing(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        const COMMAND: &str = "restore";
        let missing = self.new.keys().filter(|name| {
            let path = RepositoryPath::parse(name.as_str());
            path.is_some_and(|path| WorkFile::find(repository.root(), &path) == WorkFile::Missing)
        });
        let Some(files) = chosen(missing.cloned()) else {
            return Ok(());
        };
        git.beware_of_files(files.names(), Reach::OneCommand)?;
        let source = format!("--source={}^3", self.stash);
        let options = [
            "--quiet",
            "--worktree",
            "--ignore-skip-worktree-bits",
            &source,
        ];
        let change = git.change(repository, COMMAND, options);
        change.on_files(files.names()).run().await.map(drop)
    }

    /// Un file nuovo può averne trovato un altro con lo stesso nome: sono le due versioni di un conflitto. Fallisce se
    /// di uno non si può scegliere, perché al suo posto c'è altro: allora non è tornato, e non deve sembrarlo.
    async fn open_clashes(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        let names: Vec<_> = self.new.keys().map(String::as_str).collect();
        if names.is_empty() {
            return Ok(());
        }
        let arrived = read_registered(git.reader(), repository, &self.head, &names).await?;
        let paths = names.iter().filter_map(|name| RepositoryPath::parse(*name));
        let source = format!("{}^3", self.stash);
        let back = written_from(git, repository, &source, paths.collect()).await?;
        for (name, mine) in &self.new {
            let Some(path) = RepositoryPath::parse(name.as_str()) else {
                continue;
            };
            if back.contains(&path) {
                continue;
            }
            let Some(theirs) = arrived
                .get(name)
                .filter(|_| is_work_file(repository, &path))
            else {
                let file = path.to_string();
                return Err(GitError::Obstructed { file });
            };
            let versions = [(OURS, theirs), (THEIRS, mine)];
            let conflict = StagedFile::in_conflict(path, versions);
            conflict.restore(git, repository).await?;
            show_both(git, repository, conflict.path()).await?;
        }
        Ok(())
    }

    /// Di questi file in stage torna ciò che c'era, e nient'altro. `staged` sono quelli che adesso ne hanno una versione
    /// diversa dall'ultimo commit.
    async fn settle_stage(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        files: &BTreeSet<String>,
        staged: &BTreeSet<String>,
        two_versions: &TwoVersions,
    ) -> Result<(), GitError> {
        let (mut out, mut same, mut older) = (Vec::new(), Vec::new(), BTreeMap::new());
        for name in files {
            if let Some(ready) = two_versions.fitting.get(name) {
                older.insert(name.clone(), ready.clone());
            } else if !self.staged.contains(name) || two_versions.clashing.contains(name) {
                out.extend(staged.contains(name).then(|| name.clone()));
            } else if !staged.contains(name) {
                same.push(name.clone());
            }
        }
        if let Some(files) = chosen(out) {
            unstage_files(git, repository, &files).await?;
        }
        if let Some(files) = still_there(git.reader(), repository, same).await? {
            stage_files(git, repository, &files).await?;
        }
        if let Some(files) = chosen(older.keys().cloned()) {
            let known = older.into_iter();
            let known = known.filter_map(|(name, ready)| Some((name, ready?)));
            let versions = StagedFiles::registered(&files, &known.collect());
            versions.restore(git, repository).await?;
        }
        Ok(())
    }
}

/// I nomi li ha scritti git: uno che porta fuori dal repository non è un file da toccare.
fn chosen(names: impl IntoIterator<Item = String>) -> Option<ChosenFiles> {
    let paths = names.into_iter().filter_map(RepositoryPath::parse);
    ChosenFiles::try_from(paths.collect::<Vec<_>>()).ok()
}

/// Quelli che esistono ancora, nella cartella o in stage. Un collega può averne eliminato o spostato uno, e se l'utente
/// lo lascia così non c'è più nulla da mettere in stage.
async fn still_there(
    git: &Git,
    repository: &RepositoryLayout,
    files: Vec<String>,
) -> Result<Option<ChosenFiles>, GitError> {
    let names: Vec<_> = files.iter().map(String::as_str).collect();
    if names.is_empty() {
        return Ok(None);
    }
    let staged = read_entries(git, repository, "--stage", &names).await?;
    let is_there = |name: &String| {
        let path = RepositoryPath::parse(name.as_str());
        staged.contains_key(name) || path.is_some_and(|path| is_work_file(repository, &path))
    };
    Ok(chosen(files.into_iter().filter(is_there)))
}

/// File di cui lo stage contiene una versione diversa dall'ultimo commit.
async fn read_staged(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<BTreeSet<String>, GitError> {
    let arguments = [
        "--cached",
        "-z",
        "--name-only",
        "--no-renames",
        "HEAD",
        "--",
    ];
    let output = git
        .reading(repository, "diff-index", arguments)
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}
