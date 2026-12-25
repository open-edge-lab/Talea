//! Versione di git e verifica che sia utilizzabile e sicura.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitVersion {
    major: u32,
    minor: u32,
    patch: u32,
}

impl GitVersion {
    /// Prima versione con tutte le opzioni usate da Talea.
    pub const MINIMUM: Self = Self::new(2, 37, 0);

    /// Prima versione senza CVE-2024-32002 in ogni ramo mantenuto, dal più recente.
    const FIRST_SAFE_CLONE: [Self; 7] = [
        Self::new(2, 45, 1),
        Self::new(2, 44, 1),
        Self::new(2, 43, 4),
        Self::new(2, 42, 2),
        Self::new(2, 41, 1),
        Self::new(2, 40, 2),
        Self::new(2, 39, 4),
    ];

    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Legge l'output di `git version`, anche nelle varianti di Windows e macOS.
    pub(crate) fn parse(output: &str) -> Option<Self> {
        let number = output
            .trim()
            .strip_prefix("git version ")?
            .split_whitespace()
            .next()?;
        let mut parts = number.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        // Le versioni di prova hanno qui un testo ("2.56.0-rc2" o "2.56.rc0"): conta come zero,
        // cioè la più vecchia di quel ramo.
        let patch = parts.next().and_then(leading_number).unwrap_or(0);
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    /// Vero se clonare un repository malevolo può eseguire codice (CVE-2024-32002).
    pub fn has_unsafe_clone(self) -> bool {
        let same_branch = Self::FIRST_SAFE_CLONE
            .iter()
            .find(|safe| (safe.major, safe.minor) == (self.major, self.minor));
        match same_branch {
            Some(first_safe) => self < *first_safe,
            None => self < Self::FIRST_SAFE_CLONE[0],
        }
    }
}

fn leading_number(text: &str) -> Option<u32> {
    let digits = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());
    text[..digits].parse().ok()
}

impl fmt::Display for GitVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::GitVersion;

    #[test]
    fn versions_of_every_platform_are_recognized() {
        for (output, expected) in [
            ("git version 2.37.2.windows.2\n", GitVersion::new(2, 37, 2)),
            (
                "git version 2.39.5 (Apple Git-154)",
                GitVersion::new(2, 39, 5),
            ),
            ("git version 2.56.1", GitVersion::new(2, 56, 1)),
            ("git version 2.56.0-rc2", GitVersion::new(2, 56, 0)),
            ("git version 2.56.rc0", GitVersion::new(2, 56, 0)),
            ("git version 3.0", GitVersion::new(3, 0, 0)),
        ] {
            assert_eq!(GitVersion::parse(output), Some(expected), "{output}");
        }
    }

    #[test]
    fn other_programs_are_not_mistaken_for_git() {
        for output in ["", "git", "hub version 2.14.2", "git version unknown"] {
            assert_eq!(GitVersion::parse(output), None, "{output}");
        }
    }

    #[test]
    fn unsafe_clone_follows_the_fix_of_each_branch() {
        for unsafe_version in [(2, 37, 2), (2, 39, 3), (2, 40, 1), (2, 45, 0)] {
            let (major, minor, patch) = unsafe_version;
            assert!(
                GitVersion::new(major, minor, patch).has_unsafe_clone(),
                "{unsafe_version:?}"
            );
        }
        for safe_version in [(2, 39, 4), (2, 40, 2), (2, 45, 1), (2, 46, 0), (3, 0, 0)] {
            let (major, minor, patch) = safe_version;
            assert!(
                !GitVersion::new(major, minor, patch).has_unsafe_clone(),
                "{safe_version:?}"
            );
        }
    }
}
