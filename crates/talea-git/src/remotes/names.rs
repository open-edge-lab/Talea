//! Come si chiamano i remoti. Di solito basta guardare nella configurazione del repository, senza chiederla a git.

use std::collections::BTreeSet;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;
use crate::settings::{read_settings, split};

/// `matters` dice se quei nomi interessano: allora si chiede a git, che legge anche le impostazioni scritte altrove.
/// Niente se non interessano.
pub(crate) async fn read_remote_names(
    git: &Git,
    repository: &RepositoryLayout,
    matters: impl Fn(&BTreeSet<String>) -> bool,
) -> Result<BTreeSet<String>, GitError> {
    let content = std::fs::read(repository.common_dir().join("config")).unwrap_or_default();
    let written = Written::among(&String::from_utf8_lossy(&content));
    if !written.has_others && !matters(&written.names) {
        return Ok(BTreeSet::new());
    }
    // In un'allocazione a sé: è grande, e di solito non serve.
    let settings = Box::pin(read_settings(git, repository)).await?;
    let names = settings
        .iter()
        .filter_map(|setting| match split(&setting.key) {
            ("remote", Some(name), _) => Some(name.to_owned()),
            _ => None,
        });
    let names = names.collect();
    Ok(if matters(&names) {
        names
    } else {
        BTreeSet::new()
    })
}

#[derive(Debug, Default)]
struct Written {
    names: BTreeSet<String>,
    /// Vero se la configurazione ne include un'altra.
    has_others: bool,
}

impl Written {
    fn among(config: &str) -> Self {
        let mut found = Self::default();
        for line in config.lines() {
            // Git accetta anche `[Remote "origin"]`.
            let Some((kind, rest)) = line.trim_start().split_once(['"', ']']) else {
                continue;
            };
            match kind.to_ascii_lowercase().trim_end() {
                "[remote" => {
                    let name = rest.rsplit_once('"').map_or(rest, |(name, _)| name);
                    found.names.insert(name.to_owned());
                }
                "[include" | "[includeif" => found.has_others = true,
                _ => {}
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::Written;

    #[test]
    fn names_are_found_without_asking_git() {
        let config = "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = a\n  [Remote \"team/fork\"]\n\
            [branch \"remote\"]\n";
        let found = Written::among(config);
        assert!(found.names.iter().eq(["origin", "team/fork"]));
        assert!(!found.has_others);
        for config in ["[include]\n\tpath = x\n", "[includeIf \"gitdir:x\"]\n"] {
            assert!(Written::among(config).has_others, "{config}");
        }
    }
}
