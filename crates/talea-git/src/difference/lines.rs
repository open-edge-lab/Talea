//! Stage e scarto di singole righe.
//!
//! Il nuovo contenuto si calcola qui, sui byte della differenza, e si consegna a git già pronto: con
//! `git apply` alcune scelte non si potrebbero esprimere, e i fine riga cambierebbero.

use std::io::Write;

use talea_core::{
    ChosenFiles, ChosenLines, DifferenceVersion, PartKind, PatchLine, RepositoryLayout,
    RepositoryPath, Selection,
};

use super::parser::{FileMode, Patch, version_of};
use super::{ComparedFile, NewFile, read_new_file, staged_patch, unstaged_patch};
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::ChangingGit;
use crate::stage::{stage_files, unstage_files};
use crate::work_file::{WorkFile, set_permissions};

/// Righe scelte in una differenza che l'utente ha davanti.
#[derive(Debug, Clone, Copy)]
pub struct LineChoice<'a> {
    pub file: ComparedFile<'a>,
    pub lines: &'a ChosenLines,
    /// Se nel frattempo la differenza è cambiata, i numeri indicherebbero altre righe.
    pub version: &'a DifferenceVersion,
}

impl LineChoice<'_> {
    fn check(&self, seen: &[u8]) -> Result<(), GitError> {
        if version_of(seen) == *self.version {
            Ok(())
        } else {
            let path = self.file.path;
            Err(GitError::Outdated {
                reason: format!("{path} is no longer as it was shown"),
            })
        }
    }

    fn select<'p>(&self, difference: &Patch<'p>) -> Result<Selection<'p>, GitError> {
        let selection = Selection::find(&difference.lines, self.lines);
        let selection = selection.filter(|_| difference.has_choices());
        selection.ok_or_else(|| self.not_selectable())
    }

    fn not_selectable(&self) -> GitError {
        GitError::LinesNotSelectable {
            path: self.file.path.to_string(),
        }
    }

    fn whole_file(&self) -> Result<ChosenFiles, GitError> {
        let file = vec![self.file.path.clone()];
        ChosenFiles::try_from(file).map_err(|_| self.not_selectable())
    }
}

/// Mette in stage solo le righe scelte.
pub async fn stage_lines(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    choice: LineChoice<'_>,
) -> Result<(), GitError> {
    let path = choice.file.path;
    let output = unstaged_patch(git.reader(), repository, path).await?;
    if output.is_empty() {
        return stage_lines_of_new_file(git, repository, choice).await;
    }
    choice.check(&output)?;
    let difference = Patch::parse(&output);
    let selection = choice.select(&difference)?;
    if difference.new_mode.is_none() && selection.is_everything() {
        // Con tutte le righe se ne va anche il file.
        return stage_files(git, repository, &choice.whole_file()?).await;
    }
    let mode = difference.old_mode.or(difference.new_mode);
    let mode = mode.ok_or_else(|| choice.not_selectable())?;
    write_to_stage(git, repository, path, mode, selection.applied()).await
}

async fn stage_lines_of_new_file(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    choice: LineChoice<'_>,
) -> Result<(), GitError> {
    let path = choice.file.path;
    let NewFile { content, .. } = read_new_file(repository, path).await?;
    choice.check(&content)?;
    let listed = git
        .reader()
        .reading(repository, "ls-files", ["-z", "--", path.as_str()]);
    if !listed.output().await?.is_empty() {
        return Err(GitError::Outdated {
            reason: format!("{path} is already known to git"),
        });
    }
    let file = choice.whole_file()?;
    // Ora che git ne conosce il nome, lo confronta come farebbe con qualsiasi altro.
    let announce = git.change(repository, "add", ["--intent-to-add"]);
    announce.on_files(file.names()).run().await?;
    let work = async {
        let output = unstaged_patch(git.reader(), repository, path).await?;
        let difference = Patch::parse(&output);
        // Se un filtro ne cambia le righe, quelle scelte guardando il file non sono le stesse.
        if !is_same_but_line_endings(&difference, &Patch::of_new_file(&content)) {
            return Err(choice.not_selectable());
        }
        let selection = choice.select(&difference)?;
        let mode = difference.new_mode.ok_or_else(|| choice.not_selectable())?;
        write_to_stage(git, repository, path, mode, selection.applied()).await
    };
    let done = work.await;
    if done.is_err() {
        unstage_files(git, repository, &file).await?;
    }
    done
}

/// Vero se git ha convertito al più i fine riga del file.
fn is_same_but_line_endings(difference: &Patch<'_>, file: &Patch<'_>) -> bool {
    let mut lines = difference.lines.iter().zip(&file.lines);
    let is_same = |(git, disk): (&PatchLine<'_>, &PatchLine<'_>)| {
        disk.text == git.text || disk.text.strip_suffix(b"\r") == Some(git.text)
    };
    difference.lines.len() == file.lines.len() && lines.all(is_same)
}

/// Toglie dallo stage solo le righe scelte.
pub async fn unstage_lines(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    choice: LineChoice<'_>,
) -> Result<(), GitError> {
    let output = staged_patch(git.reader(), repository, choice.file).await?;
    choice.check(&output)?;
    let difference = Patch::parse(&output);
    let selection = choice.select(&difference)?;
    let is_whole_file = difference.old_mode.is_none() || difference.new_mode.is_none();
    if is_whole_file && selection.is_everything() {
        // Il file era stato aggiunto o eliminato: con tutte le righe torna com'era anche quello.
        return unstage_files(git, repository, &choice.whole_file()?).await;
    }
    let mode = difference.new_mode.or(difference.old_mode);
    let mode = mode.ok_or_else(|| choice.not_selectable())?;
    let content = selection.reverted();
    write_to_stage(git, repository, choice.file.path, mode, content).await
}

/// Che cosa comporta scartare delle righe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineDiscard {
    /// Le righe erano tutto ciò che distingueva il file: si scarta lui.
    WholeFile,
    /// Nuovo contenuto del file.
    Rewrite(Vec<u8>),
}

/// Calcola che cosa resta di un file di lavoro senza le righe scelte. Non cambia ancora nulla.
pub async fn read_line_discard(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    choice: LineChoice<'_>,
) -> Result<LineDiscard, GitError> {
    let path = choice.file.path;
    let output = unstaged_patch(git.reader(), repository, path).await?;
    if output.is_empty() {
        let NewFile { content, .. } = read_new_file(repository, path).await?;
        choice.check(&content)?;
        return rewrite(choice, &Patch::of_new_file(&content), &content);
    }
    choice.check(&output)?;
    let difference = Patch::parse(&output);
    let content = if difference.new_mode.is_none() {
        // È stato eliminato: le righe scelte sono quelle che tornano.
        Vec::new()
    } else {
        read_new_file(repository, path).await?.content
    };
    rewrite(choice, &difference, &content)
}

fn rewrite(
    choice: LineChoice<'_>,
    difference: &Patch<'_>,
    content: &[u8],
) -> Result<LineDiscard, GitError> {
    let selection = choice.select(difference)?;
    let is_whole_file = difference.old_mode.is_none() || difference.new_mode.is_none();
    if is_whole_file && selection.is_everything() {
        return Ok(LineDiscard::WholeFile);
    }
    let rest = selection.reverted_in_file(content);
    rest.map(LineDiscard::Rewrite)
        .ok_or_else(|| choice.not_selectable())
}

impl<'a> Patch<'a> {
    /// Differenza di un file che git non conosce, letto dal disco.
    fn of_new_file(content: &'a [u8]) -> Self {
        let lines = content.split_inclusive(|byte| *byte == b'\n');
        let lines = lines.map(|line| PatchLine {
            kind: PartKind::Added,
            text: line.strip_suffix(b"\n").unwrap_or(line),
            ends_with_newline: line.ends_with(b"\n"),
        });
        Self {
            lines: lines.collect(),
            old_mode: None,
            new_mode: Some(FileMode::Regular),
            is_binary: false,
        }
    }
}

/// Registra un contenuto nello stage, senza passare dal file di lavoro.
async fn write_to_stage(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    mode: FileMode,
    content: Vec<u8>,
) -> Result<(), GitError> {
    const HASH: &str = "hash-object";
    let reading = git
        .reader()
        .reading(repository, HASH, ["-w", "--stdin"])
        .about(content);
    let output = reading.output().await?;
    let output = String::from_utf8_lossy(&output);
    let object = ObjectId::parse(output.trim_end()).ok_or_else(|| GitError::InvalidOutput {
        command: HASH,
        reason: format!("unexpected answer {output:?}"),
    })?;
    let entry = format!("{},{object},{path}", mode.as_str());
    let arguments = ["--add", "--cacheinfo", &entry];
    let change = git.change(repository, "update-index", arguments);
    change.run().await.map(drop)
}

/// Sostituisce il contenuto di un file di lavoro, o lo ricrea se manca. I permessi non cambiano.
pub fn write_work_file(
    repository: &RepositoryLayout,
    path: &RepositoryPath,
    content: &[u8],
) -> Result<(), GitError> {
    let file = repository.root().join(path.as_str());
    let permissions = match WorkFile::find(repository.root(), path) {
        WorkFile::File { .. } => file.metadata().ok().map(|found| found.permissions()),
        WorkFile::Missing => None,
        WorkFile::Link { .. } | WorkFile::Folder | WorkFile::Obstructed => {
            return Err(GitError::Outdated {
                reason: format!("{path} is not a regular file any more"),
            });
        }
    };
    let folder = file.parent().unwrap_or(repository.root());
    let write = || {
        std::fs::create_dir_all(folder)?;
        // Prima si scrive accanto, poi si sostituisce: il file non resta mai a metà.
        let mut temporary = tempfile::NamedTempFile::new_in(folder)?;
        temporary.write_all(content)?;
        match permissions {
            Some(permissions) => temporary.as_file().set_permissions(permissions)?,
            None => set_permissions(temporary.as_file(), false)?,
        }
        temporary.persist(&file).map_err(|error| error.error)
    };
    write()
        .map(drop)
        .map_err(|error| GitError::file(&file, error))
}
