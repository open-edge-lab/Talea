//! Percorso di un file o di una cartella dentro un repository.

use std::fmt;
use std::path::{Component, Path};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Percorso relativo alla radice, con `/` come separatore, che resta di sicuro dentro il repository.
///
/// Un commit può contenere nomi che non sono file del repository: `..`, oppure su Windows
/// `\\server\cartella`. Usarli sul disco porterebbe altrove, fino a contattare quel server.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct RepositoryPath(String);

#[derive(Debug, Error)]
#[error("the path is not inside the repository")]
pub struct PathOutsideRepository;

impl RepositoryPath {
    pub fn parse(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let mut parts = Path::new(&value).components();
        let is_inside = parts.all(|part| matches!(part, Component::Normal(_)));
        (is_inside && !value.is_empty() && !value.contains('\0')).then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Vero se passa dalla cartella con i dati di git. Un commit può contenere un nome così, e lo si può mostrare, ma
    /// nessun file del progetto si trova lì: scrivendoci si avvierebbe un hook, o si cambierebbero le impostazioni.
    pub fn is_in_git_folder(&self) -> bool {
        self.0.split(['/', '\\']).any(is_git_folder)
    }
}

/// Riconosce `.git` in ogni forma in cui lo riconosce il disco, come fa git: su Windows valgono anche il nome corto, un
/// punto o uno spazio in più alla fine, e ciò che segue i due punti. Su macOS certi caratteri invisibili non contano.
fn is_git_folder(name: &str) -> bool {
    let is_ignored = |character| matches!(character, '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{206a}'..='\u{206f}' | '\u{feff}');
    let visible: String = name.chars().filter(|it| !is_ignored(*it)).collect();
    let name = visible.split(':').next().unwrap_or_default();
    let name = name.trim_end_matches(['.', ' ']);
    name.eq_ignore_ascii_case(".git") || name.eq_ignore_ascii_case("git~1")
}

impl fmt::Display for RepositoryPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<RepositoryPath> for String {
    fn from(path: RepositoryPath) -> Self {
        path.0
    }
}

impl TryFrom<String> for RepositoryPath {
    type Error = PathOutsideRepository;

    fn try_from(value: String) -> Result<Self, PathOutsideRepository> {
        Self::parse(value).ok_or(PathOutsideRepository)
    }
}

/// File scelti dall'utente: sempre almeno uno.
///
/// Per git un elenco vuoto vuol dire "tutti": non deve poterci arrivare per sbaglio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "OfferedFiles", into = "Vec<RepositoryPath>")]
pub struct ChosenFiles(Vec<RepositoryPath>);

/// Come arrivano da un'interfaccia.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(transparent)]
struct OfferedFiles(Vec<RepositoryPath>);

/// Nessuna modifica riguarda i dati di git. A volte git risponderebbe di averla fatta.
#[derive(Debug, Error)]
enum InvalidChoice {
    #[error(transparent)]
    Empty(#[from] NoFileChosen),
    #[error("{0} is among the data of git")]
    OfGit(RepositoryPath),
}

#[derive(Debug, Error)]
#[error("no file was chosen")]
pub struct NoFileChosen;

impl ChosenFiles {
    pub fn iter(&self) -> impl Iterator<Item = &RepositoryPath> {
        self.0.iter()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(RepositoryPath::as_str)
    }
}

impl TryFrom<Vec<RepositoryPath>> for ChosenFiles {
    type Error = NoFileChosen;

    fn try_from(files: Vec<RepositoryPath>) -> Result<Self, NoFileChosen> {
        if files.is_empty() {
            Err(NoFileChosen)
        } else {
            Ok(Self(files))
        }
    }
}

impl TryFrom<OfferedFiles> for ChosenFiles {
    type Error = InvalidChoice;

    fn try_from(OfferedFiles(files): OfferedFiles) -> Result<Self, InvalidChoice> {
        match files.iter().find(|file| file.is_in_git_folder()) {
            Some(file) => Err(InvalidChoice::OfGit(file.clone())),
            None => Ok(Self::try_from(files)?),
        }
    }
}

impl From<RepositoryPath> for ChosenFiles {
    fn from(file: RepositoryPath) -> Self {
        Self(vec![file])
    }
}

impl From<ChosenFiles> for Vec<RepositoryPath> {
    fn from(files: ChosenFiles) -> Self {
        files.0
    }
}

#[cfg(test)]
mod tests {
    use super::{ChosenFiles, RepositoryPath};

    #[test]
    fn paths_that_lead_elsewhere_are_refused() {
        for inside in [
            "README.md",
            "src/",
            "a b/però 🌱.txt",
            ".git/config",
            "a..b",
        ] {
            assert!(RepositoryPath::parse(inside).is_some(), "{inside:?}");
        }
        for outside in [
            "",
            "/",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "a\0b",
            "//server/x",
        ] {
            assert!(RepositoryPath::parse(outside).is_none(), "{outside:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_names_that_lead_elsewhere_are_refused() {
        for outside in [
            r"\\server\share",
            r"\\?\C:\x",
            r"\\.\pipe\x",
            r"C:\x",
            "C:x",
            r"\x",
            r"a\..\..\x",
        ] {
            assert!(RepositoryPath::parse(outside).is_none(), "{outside:?}");
        }
    }

    #[test]
    fn the_folder_of_git_is_recognised_in_every_form() {
        for inside in [
            ".git",
            ".git/hooks/pre-commit",
            "sub/.GIT/config",
            ".git. ./config",
            "GIT~1/config",
            ".git::$INDEX_ALLOCATION/config",
            ".g\u{200c}it/config",
            "sub\\.git\\config",
        ] {
            let path = RepositoryPath::parse(inside).unwrap();
            assert!(path.is_in_git_folder(), "{inside:?}");
        }
        for outside in [
            ".gitignore",
            ".github/workflows/ci.yml",
            ".git.txt",
            "git/config",
            "git~2",
            "a.git/config",
            "docs/. git",
        ] {
            let path = RepositoryPath::parse(outside).unwrap();
            assert!(!path.is_in_git_folder(), "{outside:?}");
        }
    }

    #[test]
    fn invalid_text_is_refused_at_the_boundary() {
        assert!(serde_json::from_str::<RepositoryPath>(r#""a/b""#).is_ok());
        assert!(serde_json::from_str::<RepositoryPath>(r#""../b""#).is_err());
    }

    #[test]
    fn an_empty_choice_is_refused() {
        assert!(serde_json::from_str::<ChosenFiles>("[]").is_err());
        assert!(serde_json::from_str::<ChosenFiles>(r#"["a", "../b"]"#).is_err());
        assert!(serde_json::from_str::<ChosenFiles>(r#"["a", ".git/config"]"#).is_err());
        let chosen: ChosenFiles = serde_json::from_str(r#"["a", "b"]"#).unwrap();
        assert_eq!(chosen.names().collect::<Vec<_>>(), ["a", "b"]);
    }
}
