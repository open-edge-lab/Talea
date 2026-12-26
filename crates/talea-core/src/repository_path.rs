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
#[serde(try_from = "Vec<RepositoryPath>", into = "Vec<RepositoryPath>")]
pub struct ChosenFiles(Vec<RepositoryPath>);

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
    fn invalid_text_is_refused_at_the_boundary() {
        assert!(serde_json::from_str::<RepositoryPath>(r#""a/b""#).is_ok());
        assert!(serde_json::from_str::<RepositoryPath>(r#""../b""#).is_err());
    }

    #[test]
    fn an_empty_choice_is_refused() {
        assert!(serde_json::from_str::<ChosenFiles>("[]").is_err());
        assert!(serde_json::from_str::<ChosenFiles>(r#"["a", "../b"]"#).is_err());
        let chosen: ChosenFiles = serde_json::from_str(r#"["a", "b"]"#).unwrap();
        assert_eq!(chosen.names().collect::<Vec<_>>(), ["a", "b"]);
    }
}
