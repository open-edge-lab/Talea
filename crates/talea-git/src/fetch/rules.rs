//! Che cosa vuole ricevere l'utente da un remoto, secondo la sua configurazione.

use std::collections::BTreeSet;

use super::download::Download;
use crate::error::GitError;
use crate::settings::{Setting, read_settings, split};
use crate::work_file::folded;

/// Quali tag si ricevono.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum WantedTags {
    /// Quelli dei commit che ci sono qui.
    #[default]
    Usual,
    /// Anche quelli che non portano a nessun branch.
    All,
    None,
}

#[derive(Debug, Default)]
pub(super) struct FetchRules {
    /// Quali branch si ricordano qui, con il nome che hanno nel remoto. Di solito tutti: `*`.
    kept: Vec<String>,
    /// Regole che dicono che cosa non ricevere, come `^refs/heads/wip/*`.
    refused: Vec<String>,
    /// Tutte le altre: le segue git. Per esempio, chi tiene qui anche le pull request.
    others: Vec<String>,
    /// Dove scrivono quelle, fra i branch di questo remoto.
    elsewhere: Vec<String>,
    pub tags: WantedTags,
    /// Vero se l'utente non vuole più vedere i branch che nel remoto non ci sono più.
    pub prunes: bool,
    /// Branch di questo remoto che ne segue uno locale.
    pub followed: BTreeSet<String>,
    /// Vero se git può scrivere anche i percorsi che per Windows sono troppo lunghi.
    pub has_long_paths: bool,
}

impl FetchRules {
    pub async fn read(download: &Download<'_>) -> Result<Self, GitError> {
        let settings = read_settings(download.git.reader(), download.repository).await?;
        let branches = download.network.known().branches();
        let branches: BTreeSet<_> = branches.map(folded).collect();
        Ok(Self::among(&settings, download.remote, |branch| {
            branches.contains(&folded(branch))
        }))
    }

    /// `is_here` dice se un branch locale c'è ancora: la sua configurazione può essere rimasta.
    fn among(settings: &[Setting], remote: &str, is_here: impl Fn(&str) -> bool) -> Self {
        let mut rules = Self::default();
        let mut follows_here = BTreeSet::new();
        let mut merges = Vec::new();
        let mut prunes = (None, None);
        for Setting { key, value, .. } in settings {
            match split(key) {
                ("remote", Some(name), "fetch") if name == remote => rules.add(remote, value),
                ("remote", Some(name), "tagopt") if name == remote => {
                    rules.tags = match value.as_str() {
                        "--tags" => WantedTags::All,
                        "--no-tags" => WantedTags::None,
                        _ => WantedTags::Usual,
                    };
                }
                ("remote", Some(name), "prune") if name == remote => prunes.0 = Some(is_yes(value)),
                ("fetch", None, "prune") => prunes.1 = Some(is_yes(value)),
                ("core", None, "longpaths") => rules.has_long_paths = is_yes(value),
                ("branch", Some(branch), "remote") => {
                    if value == remote {
                        follows_here.insert(branch);
                    } else {
                        follows_here.remove(branch);
                    }
                }
                ("branch", Some(branch), "merge") => merges.push((branch, value)),
                _ => {}
            }
        }
        rules.prunes = prunes.0.or(prunes.1).unwrap_or(false);
        let own = merges
            .into_iter()
            .filter(|(branch, _)| follows_here.contains(branch) && is_here(branch));
        let names = own.filter_map(|(_, name)| name.strip_prefix("refs/heads/"));
        rules.followed = names.map(str::to_owned).collect();
        rules
    }

    /// Quelle di un remoto appena aggiunto.
    #[cfg(test)]
    pub fn usual(remote: &str) -> Self {
        let mut rules = Self::default();
        rules.add(remote, &format!("+refs/heads/*:refs/remotes/{remote}/*"));
        rules
    }

    /// Come dopo un clone di un branch solo.
    #[cfg(test)]
    pub fn receive_only(&mut self, name: &str) {
        self.kept = vec![name.to_owned()];
    }

    fn add(&mut self, remote: &str, rule: &str) {
        if rule.starts_with('^') {
            self.refused.push(rule.to_owned());
        } else if let Some(names) = usual_names(remote, rule) {
            self.kept.push(names.to_owned());
        } else if !rule.is_empty() {
            let place = rule.split_once(':').map(|(_, place)| place);
            let own = place.and_then(|place| {
                let place = place.strip_prefix("refs/remotes/")?.strip_prefix(remote)?;
                place.strip_prefix('/')
            });
            self.elsewhere.extend(own.map(str::to_owned));
            self.others.push(rule.to_owned());
        }
    }

    /// Vero se l'utente vuole ricevere questo branch.
    pub fn wants(&self, name: &str) -> bool {
        let full = format!("refs/heads/{name}");
        let refused = self
            .refused
            .iter()
            .filter_map(|rule| rule.strip_prefix('^'));
        self.kept.iter().any(|names| includes(names, name))
            && !refused.into_iter().any(|names| includes(names, &full))
    }

    /// Vero se qui lo può aver scritto un'altra regola.
    pub fn is_from_elsewhere(&self, name: &str) -> bool {
        self.elsewhere.iter().any(|names| includes(names, name))
    }

    /// Regole da consegnare a git, una per riga. Niente se le segue tutte Talea.
    pub fn for_git(&self) -> Option<Vec<u8>> {
        if self.others.is_empty() {
            return None;
        }
        let rules: Vec<_> = self
            .others
            .iter()
            .chain(&self.refused)
            .map(String::as_str)
            .collect();
        Some(rules.join("\n").into_bytes())
    }
}

/// I branch di una regola come quelle che scrive git: `+refs/heads/*:refs/remotes/origin/*`. Ognuno si ricorda con il
/// nome che ha nel remoto.
pub(crate) fn usual_names<'a>(remote: &str, rule: &'a str) -> Option<&'a str> {
    let (there, here) = rule.strip_prefix("+refs/heads/")?.split_once(':')?;
    let here = here.strip_prefix("refs/remotes/")?.strip_prefix(remote)?;
    (here.strip_prefix('/')? == there).then_some(there)
}

/// In una regola `*` compare una volta sola, e vale anche per ciò che contiene `/`.
fn includes(names: &str, name: &str) -> bool {
    match names.split_once('*') {
        Some((start, end)) => {
            let rest = name.strip_prefix(start);
            rest.is_some_and(|rest| rest.ends_with(end))
        }
        None => names == name,
    }
}

fn is_yes(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    ["true", "yes", "on", "1"].contains(&value.as_str())
}

#[cfg(test)]
mod tests {
    use super::{FetchRules, WantedTags};
    use crate::settings::Setting;

    fn rules(settings: &[(&str, &str)]) -> FetchRules {
        let settings = settings.iter().map(|(key, value)| Setting {
            key: (*key).to_owned(),
            value: (*value).to_owned(),
            is_from_repository: true,
        });
        let settings: Vec<_> = settings.collect();
        FetchRules::among(&settings, "origin", |branch| branch != "gone")
    }

    #[test]
    fn the_usual_rules_are_followed_by_talea() {
        let rules = rules(&[
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ("remote.origin.fetch", "^refs/heads/wip/*"),
            ("remote.other.fetch", "+refs/pull/*:refs/remotes/other/*"),
            ("remote.other.tagopt", "--tags"),
            ("fetch.prune", "true"),
            ("remote.origin.prune", "false"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/main"),
            ("branch.mine.remote", "other"),
            ("branch.mine.merge", "refs/heads/theirs"),
            ("branch.gone.remote", "origin"),
            ("branch.gone.merge", "refs/heads/gone"),
        ]);
        assert!(rules.wants("main") && rules.wants("topic/a"));
        assert!(!rules.wants("wip/a"));
        assert_eq!((rules.tags, rules.prunes), (WantedTags::Usual, false));
        assert_eq!(rules.followed, ["main".to_owned()].into());
        assert_eq!(rules.for_git(), None);
    }

    #[test]
    fn the_others_are_left_to_git() {
        let requests = "+refs/pull/*/head:refs/remotes/origin/pr/*";
        let rules = rules(&[
            (
                "remote.origin.fetch",
                "+refs/heads/main:refs/remotes/origin/main",
            ),
            ("remote.origin.fetch", requests),
            // Senza il `+` git non accetta un branch riscritto.
            ("remote.origin.fetch", "refs/heads/a:refs/remotes/origin/a"),
            ("remote.origin.fetch", "^refs/pull/1/head"),
            ("remote.origin.tagopt", "--no-tags"),
            ("remote.origin.prune", "yes"),
        ]);
        assert!(rules.wants("main") && !rules.wants("topic") && !rules.wants("a"));
        assert!(rules.is_from_elsewhere("pr/12") && !rules.is_from_elsewhere("main"));
        assert_eq!((rules.tags, rules.prunes), (WantedTags::None, true));
        let expected = format!("{requests}\nrefs/heads/a:refs/remotes/origin/a\n^refs/pull/1/head");
        assert_eq!(rules.for_git().unwrap(), expected.into_bytes());
    }
}
