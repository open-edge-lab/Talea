//! Configurazione di un repository, com'è scritta nei suoi file.

mod harmless;
mod harmless_names;
mod programs;

use std::collections::{BTreeSet, HashSet};
use std::path::{Component, Path, PathBuf};

use talea_core::RepositoryLayout;

pub use self::harmless::is_harmless;
pub use self::programs::{
    delegates_merges, filter_name, hook_name, is_off_when_empty, merge_driver, names_a_program,
};
use crate::error::GitError;
use crate::runner::Git;
use crate::work_trees::is_on_another_computer;

const COMMAND: &str = "config";

/// Anche con decine di migliaia di branch ne bastano molti di meno.
const LARGEST_BYTES: u64 = 16 * 1024 * 1024;

/// File inclusi oltre i quali Talea rinuncia. Leggerne solo una parte nasconderebbe ciò che c'è negli altri.
const MOST_INCLUDED: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Setting {
    pub key: String,
    pub value: String,
    pub is_from_repository: bool,
}

/// Impostazioni nell'ordine in cui git le considera: vale l'ultima. Mancano quelle con cui Talea protegge i
/// propri comandi.
pub async fn read_settings(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<Setting>, GitError> {
    let found = read(git, repository).await?;
    Ok(found.into_iter().map(|found| found.setting).collect())
}

/// Come [`read_settings`], con quelle dei file che il repository include solo in certe condizioni, per
/// esempio su un altro branch: varrebbero appena la condizione si avvera.
pub async fn read_possible_settings(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<PossibleSettings, GitError> {
    let mut found = read(git, repository).await?;
    let mut included = BTreeSet::new();
    let mut index = 0;
    // L'elenco cresce mentre lo si percorre: un file incluso ne può includere altri.
    while let Some(file) = found.get(index).map(FoundSetting::included_file) {
        index += 1;
        let Some(file) = file else {
            continue;
        };
        if !included.insert(file.clone()) {
            continue;
        }
        if included.len() > MOST_INCLUDED {
            return Err(GitError::InvalidOutput {
                command: COMMAND,
                reason: "the configuration includes too many files".to_owned(),
            });
        }
        found.extend(read_file(git, repository, &file).await?);
    }
    // Le impostazioni di un file già attivo si trovano due volte.
    let mut known = HashSet::new();
    let settings = found.into_iter().map(|found| found.setting);
    let settings = settings.filter(|setting| known.insert(setting.clone()));
    let settings = settings.collect();
    Ok(PossibleSettings { settings, included })
}

/// Vero se uno sparse checkout tiene sul disco solo una parte dei file.
pub fn is_sparse(settings: &[Setting]) -> bool {
    let mut settings = settings.iter();
    let known = settings.rfind(|setting| setting.key == "core.sparsecheckout");
    known.is_some_and(|setting| setting.value != "false")
}

/// Impostazioni di un repository, comprese quelle che non valgono ancora.
#[derive(Debug)]
pub struct PossibleSettings {
    pub settings: Vec<Setting>,
    /// File inclusi dal repository, anche se non esistono.
    pub included: BTreeSet<PathBuf>,
}

/// Impostazione, con il file in cui è scritta.
struct FoundSetting {
    setting: Setting,
    file: PathBuf,
}

impl FoundSetting {
    /// File che il repository chiede di leggere insieme ai suoi.
    fn included_file(&self) -> Option<PathBuf> {
        let Setting {
            key,
            value,
            is_from_repository,
        } = &self.setting;
        let is_include = key == "include.path"
            || (key.starts_with("includeif.") && key.to_ascii_lowercase().ends_with(".path"));
        // Quelli che partono dalla cartella dell'utente li ha scritti lui.
        let is_known = value.is_empty() || value.starts_with(['~', '%']);
        if !is_from_repository || !is_include || is_known {
            return None;
        }
        let folder = self.file.parent().unwrap_or(&self.file);
        let file = without_steps_back(&folder.join(value));
        (!is_on_another_computer(&file, folder)).then_some(file)
    }
}

/// `.git/../shared.config` è fra i file di lavoro, non fra i dati di git.
pub fn without_steps_back(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            other => plain.push(other),
        }
    }
    plain
}

async fn read(git: &Git, repository: &RepositoryLayout) -> Result<Vec<FoundSetting>, GitError> {
    let arguments = ["--list", "--show-scope", "--show-origin", "-z"];
    let reading = git.reading(repository, COMMAND, arguments);
    let output = reading.up_to(LARGEST_BYTES).output().await?;
    parse(&output, repository.root()).ok_or_else(unreadable)
}

/// Impostazioni di un file incluso. Niente se non esiste, o non è un file di configurazione.
async fn read_file(
    git: &Git,
    repository: &RepositoryLayout,
    file: &Path,
) -> Result<Vec<FoundSetting>, GitError> {
    let arguments = ["--file".into(), file.as_os_str().to_owned()];
    let arguments = arguments
        .into_iter()
        .chain(["--list", "-z"].map(Into::into));
    let reading = git.reading(repository, COMMAND, arguments);
    let output = match reading.up_to(LARGEST_BYTES).output().await {
        Err(GitError::Failed { .. }) => return Ok(Vec::new()),
        output => output?,
    };
    let entries = output.split(|byte| *byte == 0);
    let entries = entries.filter(|entry| !entry.is_empty());
    let settings = entries.map(|entry| {
        Some(FoundSetting {
            setting: parse_entry(entry, true)?,
            file: file.to_owned(),
        })
    });
    settings.collect::<Option<_>>().ok_or_else(unreadable)
}

fn unreadable() -> GitError {
    GitError::InvalidOutput {
        command: COMMAND,
        // Un programma che non si può nominare non si potrebbe spegnere né mostrare all'utente.
        reason: "a program has a name that is not valid UTF-8".to_owned(),
    }
}

/// Per ogni impostazione git scrive da dove viene, in quale file si trova, il nome, un a capo e il valore.
/// Il file è `file:` e un percorso, che può partire dalla cartella in cui git lavora.
fn parse(output: &[u8], root: &Path) -> Option<Vec<FoundSetting>> {
    let mut fields = output.split(|byte| *byte == 0);
    let mut settings = Vec::new();
    while let (Some(scope), Some(place), Some(entry)) =
        (fields.next(), fields.next(), fields.next())
    {
        // Le impostazioni del comando sono quelle con cui Talea protegge le letture.
        if scope == b"command" {
            continue;
        }
        let is_from_repository = matches!(scope, b"local" | b"worktree");
        let place = String::from_utf8_lossy(place);
        let file = root.join(place.strip_prefix("file:").unwrap_or(&place));
        let setting = parse_entry(entry, is_from_repository)?;
        settings.push(FoundSetting { setting, file });
    }
    Some(settings)
}

/// Niente se indica un programma e il suo nome non si può leggere.
fn parse_entry(entry: &[u8], is_from_repository: bool) -> Option<Setting> {
    let mut parts = entry.splitn(2, |byte| *byte == b'\n');
    let key = String::from_utf8_lossy(parts.next()?).into_owned();
    let value = String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
    if key.contains(char::REPLACEMENT_CHARACTER) && names_a_program(&key, &value) {
        return None;
    }
    Some(Setting {
        key,
        value,
        is_from_repository,
    })
}

/// Divide `sezione.sottosezione.nome`. La sottosezione può contenere punti, o mancare.
pub fn split(key: &str) -> (&str, Option<&str>, &str) {
    let (section, rest) = key.split_once('.').unwrap_or((key, ""));
    match rest.rsplit_once('.') {
        Some((subsection, name)) => (section, Some(subsection), name),
        None => (section, None, rest),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Setting, parse, without_steps_back};

    #[test]
    fn settings_are_told_apart_by_who_wrote_them() {
        let output = b"system\0file:C:/git/config\0filter.lfs.clean\ngit-lfs clean -- %f\0\
            global\0file:C:/me/.gitconfig\0user.name\nZo\xeb\0\
            local\0file:.git/config\0filter.with.dots=and equals.smudge\nfirst\nsecond\0\
            local\0file:.git/config\0core.bare\0\
            worktree\0file:.git/config.worktree\0lfs.extension.evil.clean\nevil\0\
            command\0command line:\0core.hookspath\nC:/git.exe\0";

        let found = parse(output, Path::new("/work")).unwrap();

        let settings: Vec<_> = found.iter().map(|found| found.setting.clone()).collect();
        let expected = [
            ("filter.lfs.clean", "git-lfs clean -- %f", false),
            ("user.name", "Zo\u{fffd}", false),
            ("filter.with.dots=and equals.smudge", "first\nsecond", true),
            ("core.bare", "", true),
            ("lfs.extension.evil.clean", "evil", true),
        ];
        let expected = expected.map(|(key, value, is_from_repository)| Setting {
            key: key.to_owned(),
            value: value.to_owned(),
            is_from_repository,
        });
        assert_eq!(settings, expected);
        assert_eq!(found[2].file, Path::new("/work/.git/config"));
    }

    #[test]
    fn included_files_are_found_where_they_are() {
        let found = without_steps_back(Path::new("/work/.git/.././shared.config"));
        assert_eq!(found, Path::new("/work/shared.config"));
    }

    #[test]
    fn a_program_whose_name_cannot_be_read_is_refused() {
        for hidden in [
            b"local\0file:.git/config\0filter.\xff.clean\nevil\0".as_slice(),
            b"local\0file:.git/config\0hook.\xff.command\nevil\0",
        ] {
            assert!(parse(hidden, Path::new("/work")).is_none());
        }
        let harmless = b"local\0file:.git/config\0branch.\xff.remote\norigin\0";
        assert_eq!(parse(harmless, Path::new("/work")).unwrap().len(), 1);
    }
}
