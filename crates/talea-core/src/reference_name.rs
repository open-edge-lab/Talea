//! Nomi di branch e tag.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Nome di un branch o di un tag che git accetta. Non può sembrare un'opzione.
///
/// Le regole sono in <https://git-scm.com/docs/git-check-ref-format>.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct ReferenceName(String);

/// Branch locale, o di un remoto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AnyBranch {
    Local {
        name: ReferenceName,
    },
    Remote {
        remote: ReferenceName,
        name: ReferenceName,
    },
}

impl AnyBranch {
    /// Nome completo, che non si può confondere con quello di un tag.
    pub fn full_name(&self) -> String {
        match self {
            Self::Local { name } => format!("refs/heads/{name}"),
            Self::Remote { remote, name } => format!("refs/remotes/{remote}/{name}"),
        }
    }
}

/// Come lo scrive git: `topic`, `origin/topic`.
impl fmt::Display for AnyBranch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local { name } => name.fmt(formatter),
            Self::Remote { remote, name } => write!(formatter, "{remote}/{name}"),
        }
    }
}

#[derive(Debug, Error)]
#[error("git does not accept this name for a branch or a tag")]
pub struct InvalidReferenceName;

impl ReferenceName {
    pub fn parse(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        let is_forbidden = |character: char| {
            character.is_ascii_control()
                || matches!(
                    character,
                    ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\' | '\u{7f}'
                )
        };
        let is_valid = !name.contains(is_forbidden)
            && !name.contains("..")
            && !name.contains("@{")
            && !name.starts_with('-')
            && !name.ends_with('.')
            && !matches!(name.as_str(), "@" | "HEAD")
            && name.split('/').all(is_valid_part);
        is_valid.then_some(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_valid_part(part: &str) -> bool {
    let is_lock = part.strip_suffix(".lock").is_some();
    !part.is_empty() && !part.starts_with('.') && !is_lock
}

impl fmt::Display for ReferenceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for ReferenceName {
    type Error = InvalidReferenceName;

    fn try_from(name: String) -> Result<Self, InvalidReferenceName> {
        Self::parse(name).ok_or(InvalidReferenceName)
    }
}

impl From<ReferenceName> for String {
    fn from(name: ReferenceName) -> Self {
        name.0
    }
}

#[cfg(test)]
mod tests {
    use super::ReferenceName;

    #[test]
    fn names_follow_the_rules_of_git() {
        for valid in ["main", "feature/ramo-è-🌱", "v1.0", "a.b/c@d", "x{y}", "@a"] {
            assert!(ReferenceName::parse(valid).is_some(), "{valid}");
        }
        for invalid in [
            "", "-d", "a b", "a..b", ".a", "a/.b", "a.", "a/", "/a", "a//b", "a.lock", "a.lock/b",
            "a~1", "a^", "a:b", "a?", "a*", "a[b", "a\\b", "a@{1}", "@", "HEAD", "a\u{7f}", "a\n",
        ] {
            assert!(ReferenceName::parse(invalid).is_none(), "{invalid:?}");
        }
    }
}
