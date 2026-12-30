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
    /// Vero se la configurazione ne include un'altra, o se di un remoto non si capisce il nome.
    has_others: bool,
}

impl Written {
    fn among(config: &str) -> Self {
        let mut found = Self::default();
        for line in config.lines() {
            // Git accetta anche `[Remote "origin"]`.
            let line = line.trim();
            let kind = line.to_ascii_lowercase();
            if kind.starts_with("[include") {
                found.has_others = true;
            } else if kind.starts_with("[remote") {
                match simple_name(line) {
                    Some(name) => {
                        found.names.insert(name.to_owned());
                    }
                    None => found.has_others = true,
                }
            }
        }
        found
    }
}

/// Il nome in una riga come le scrive git: `[remote "origin"]`. Niente se è scritta in un altro modo.
fn simple_name(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once(' ')?;
    let name = rest.strip_prefix('"')?.strip_suffix("\"]")?;
    (!name.contains(['"', '\\', ']'])).then_some(name)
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
        for config in [
            "[include]\n\tpath = x\n",
            "[includeIf \"gitdir:x\"]\n",
            "[remote \"team/fork\"] url = \"x\"\n",
            "[remote \"fork\"] # \"x\"]\n",
            "[remote.fork]\n",
            "[remote  \"fork\"]\n",
            "[remote \"a\\\"b\"]\n",
        ] {
            assert!(Written::among(config).has_others, "{config}");
        }
    }
}
