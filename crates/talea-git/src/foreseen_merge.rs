//! Un'unione calcolata prima di cominciarla, e poi applicata in un passo solo.
//!
//! Dalla versione 2.38, se non riesce, `git merge` torna indietro da sé: riscrive i file come nell'ultimo commit e
//! riprende le modifiche da uno stash. Ciò che uno stash non contiene sparisce: i file nascosti a git, un altro
//! repository al posto di un file, ciò che si salva nel frattempo. Basta che un programma tenga aperto un file.
//!
//! Qui il risultato lo calcola `git merge-tree`, che non tocca né stage né file. A `git merge` lo si consegna con una
//! strategia che lo scrive come farebbe `git switch`, e che non gli dice mai di tornare indietro. Commit, messaggio,
//! hook e firma restano i suoi.

mod strategy;

use std::collections::BTreeSet;

use talea_core::{AnyBranch, CommitId, Head, RepositoryLayout};

pub(crate) use self::strategy::{STRATEGY, Strategy};
use crate::arrivals::Arrival;
use crate::commit::COMPARE;
use crate::error::GitError;
use crate::head::read_head;
use crate::object_id::ObjectId;
use crate::overwriting::find_overwritten;
use crate::runner::{ChangingGit, Git};
use crate::settings::read_settings;
use crate::staged_file::{OURS, THEIRS};
use crate::version::GitVersion;

/// Prima versione che sa calcolare un'unione da parte. È anche la prima in cui `git merge` torna indietro da sé.
const FIRST_FORESEEING: GitVersion = GitVersion::new(2, 38, 0);

/// Modo di un file che non c'è.
const MISSING: &str = "000000";

/// Un'unione già calcolata. Stage e file sono ancora quelli di prima.
#[derive(Debug, Clone)]
pub struct ForeseenMerge {
    /// Tutti i file, anche quelli in conflitto, con i segni delle due versioni.
    tree: ObjectId,
    /// Versioni dei file in conflitto, come le vuole lo stage.
    conflicts: StageEntries,
    /// Gli altri file che cambiano, come se fossero in conflitto: serve se ci si ferma a metà.
    unfinished: StageEntries,
    /// Ciò che git racconta mentre unisce, come `CONFLICT (content): Merge conflict in a.txt`.
    messages: String,
    /// Vero se dei file sono finiti in una cartella che uno dei due branch ha rinominato.
    follows_folders: bool,
}

/// Voci da scrivere nello stage, al posto di quelle che ci sono.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct StageEntries {
    names: BTreeSet<String>,
    /// `<modo> <oggetto> <versione>`, un tab e il nome.
    lines: Vec<String>,
}

impl StageEntries {
    fn add(&mut self, description: &str, name: &str) {
        self.names.insert(name.to_owned());
        self.lines.push(format!("{description}\t{name}"));
    }

    /// Per `git update-index --index-info`: prima si toglie ciò che c'è, con un oggetto di soli zeri, poi si aggiungono le
    /// versioni.
    fn as_input(&self, nothing: &str) -> Vec<u8> {
        let removed = self.names.iter();
        let removed = removed.map(|name| format!("0 {nothing}\t{name}\0"));
        let added = self.lines.iter().map(|line| format!("{line}\0"));
        removed.chain(added).collect::<String>().into_bytes()
    }
}

/// Calcola l'unione di un commit in quello corrente. `branch` è il nome con cui l'utente lo conosce, e che ritroverà nei
/// file in conflitto.
///
/// Niente se bisogna lasciar fare a git: la sua versione non sa calcolarla, o l'utente ha scelto delle opzioni sue.
pub async fn foresee_merge(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &AnyBranch,
    commit: CommitId,
) -> Result<Option<ForeseenMerge>, GitError> {
    if git.reader().version() < FIRST_FORESEEING {
        return Ok(None);
    }
    // Le cartelle rinominate si possono seguire: che cosa coprirebbero lo si vede dal risultato.
    git.follow_folders();
    let merged = async {
        let commit_name = commit.to_string();
        let mut merged = merge_apart(git, repository, &commit_name).await?;
        if merged.follows_folders {
            let arrivals = [merged.arrival()];
            let covered = find_overwritten(git.reader(), repository, &arrivals).await?;
            if !covered.is_empty() {
                // Lì c'è un file che git non conosce. Quelli nuovi restano nella loro cartella.
                git.leave_folders();
                merged = merge_apart(git, repository, &commit_name).await?;
            }
        }
        if !merged.has_conflicts() {
            return Ok(merged);
        }
        // Nei file in conflitto git scrive il commit così come glielo si indica. Un nome è più chiaro, se vuol dire
        // ancora quel commit: potrebbe essere anche quello di un tag, o essersi spostato.
        let name = branch.to_string();
        let named = merge_apart(git, repository, &name).await;
        Ok(match named {
            Ok(named) if is_name_of(git.reader(), repository, &name, commit).await => named,
            _ => merged,
        })
    };
    let (merged, has_options) =
        tokio::try_join!(merged, has_merge_options(git.reader(), repository))?;
    if has_options {
        // Se seguirle, unendo da solo, git lo deve sapere da chi controlla che cosa coprirebbe.
        git.leave_folders();
        return Ok(None);
    }
    Ok(Some(merged))
}

async fn merge_apart(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    other: &str,
) -> Result<ForeseenMerge, GitError> {
    const COMMAND: &str = "merge-tree";
    let arguments = ["--write-tree", "-z", "--messages", "HEAD", other];
    let change = git.change(repository, COMMAND, arguments);
    let change = change.leaving_nested_alone().following_folders();
    let answer = change.answer().await?;
    // Con dei conflitti risponde 1.
    if !matches!(answer.exit_code, Some(0 | 1)) {
        return Err(answer.into_failure(COMMAND));
    }
    let output = String::from_utf8_lossy(&answer.stdout);
    let invalid = || GitError::InvalidOutput {
        command: COMMAND,
        reason: format!("unexpected answer {output:?}"),
    };
    let mut fields = output.split('\0');
    let tree = fields
        .next()
        .and_then(ObjectId::parse)
        .ok_or_else(invalid)?;
    let mut conflicts = StageEntries::default();
    for field in fields.by_ref().take_while(|field| !field.is_empty()) {
        let (description, name) = field.split_once('\t').ok_or_else(invalid)?;
        conflicts.add(description, name);
    }
    let messages = read_messages(fields);
    let is_about_folders = |(kind, _): &(&str, &str)| kind.contains("directory rename");
    Ok(ForeseenMerge {
        unfinished: read_versions(git.reader(), repository, tree).await?,
        tree,
        conflicts,
        follows_folders: messages.iter().any(is_about_folders),
        messages: messages.into_iter().map(|(_, text)| text).collect(),
    })
}

/// Messaggi con il loro tipo. Per ognuno: quanti file riguarda, i loro nomi, il tipo e il testo.
fn read_messages<'a>(mut fields: impl Iterator<Item = &'a str>) -> Vec<(&'a str, &'a str)> {
    let mut messages = Vec::new();
    while let Some(Ok(count)) = fields.next().map(str::parse::<usize>) {
        let mut rest = fields.by_ref().skip(count);
        let (Some(kind), Some(text)) = (rest.next(), rest.next()) else {
            break;
        };
        messages.push((kind, text));
    }
    messages
}

/// File diversi fra l'ultimo commit e il risultato, con tutte e due le versioni.
async fn read_versions(
    git: &Git,
    repository: &RepositoryLayout,
    tree: ObjectId,
) -> Result<StageEntries, GitError> {
    let tree = tree.to_string();
    let arguments = ["-r", "--raw", "-z", "--no-renames", "HEAD", &tree, "--"];
    let output = git.reading(repository, COMPARE, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let mut fields = output.split_terminator('\0');
    let mut versions = StageEntries::default();
    // Per ogni file `:<modo> <modo> <prima> <dopo> <stato>`, poi il nome.
    while let (Some(description), Some(name)) = (fields.next(), fields.next()) {
        let parts: Vec<_> = description.trim_start_matches(':').split(' ').collect();
        let [before, after, old, new, _] = parts.as_slice() else {
            return Err(GitError::InvalidOutput {
                command: COMPARE,
                reason: format!("unexpected difference {description:?}"),
            });
        };
        for (mode, object, version) in [(before, old, OURS), (after, new, THEIRS)] {
            if *mode != MISSING {
                versions.add(&format!("{mode} {object} {version}"), name);
            }
        }
    }
    Ok(versions)
}

/// Vero se da solo, senza dire che è un branch, un nome indica quel commit.
async fn is_name_of(
    git: &Git,
    repository: &RepositoryLayout,
    name: &str,
    commit: CommitId,
) -> bool {
    let arguments = ["--verify".to_owned(), format!("{name}^{{commit}}")];
    let found = git.reading(repository, "rev-parse", arguments);
    let found = found.output().await;
    found.is_ok_and(|found| String::from_utf8_lossy(&found).trim() == commit.to_string())
}

/// Vero se per il branch corrente l'utente ha scelto come unire (`branch.<nome>.mergeOptions`).
async fn has_merge_options(git: &Git, repository: &RepositoryLayout) -> Result<bool, GitError> {
    let (settings, head) =
        tokio::try_join!(read_settings(git, repository), read_head(git, repository))?;
    let Head::Branch { name, .. } = head else {
        return Ok(false);
    };
    let key = format!("branch.{name}.mergeoptions");
    let chosen = settings.iter().rfind(|setting| setting.key == key);
    Ok(chosen.is_some_and(|chosen| !chosen.value.trim().is_empty()))
}

impl ForeseenMerge {
    pub fn arrival(&self) -> Arrival {
        Arrival::Merged {
            tree: self.tree.to_string(),
            conflicted: self.conflicts.names.clone(),
        }
    }

    pub(crate) fn has_conflicts(&self) -> bool {
        !self.conflicts.names.is_empty()
    }

    /// File che l'unione cambierà, o di cui bisognerà scegliere una versione.
    pub fn names(&self) -> BTreeSet<String> {
        &self.unfinished.names | &self.conflicts.names
    }
}
