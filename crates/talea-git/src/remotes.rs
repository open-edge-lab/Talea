//! Remoti di un repository.

#[cfg(test)]
mod tests;

mod changing;
mod names;

use std::collections::BTreeMap;

use talea_core::{Head, Remote, RepositoryLayout};

pub use self::changing::{
    RemoteBranches, add_remote, change_remote_url, follow_branch, read_remote_branches,
    remove_remote, rename_remote, track_remote_branch,
};
pub(crate) use self::names::read_remote_names;
use crate::error::GitError;
use crate::head::read_head;
use crate::runner::Git;
use crate::settings::{Setting, read_settings, split};
use crate::text::without_passwords;
use crate::version::GitVersion;

/// Remoti di un repository, e quale usa il branch corrente.
#[derive(Debug, Clone, Default)]
pub struct Remotes {
    /// In ordine alfabetico. Mancano quelli senza un indirizzo.
    pub all: Vec<Remote>,
    current: Option<String>,
    /// A cui invia il branch corrente, se non è lo stesso.
    sending: Option<String>,
}

impl Remotes {
    pub fn named(&self, name: &str) -> Option<&Remote> {
        self.all.iter().find(|remote| remote.name == name)
    }

    /// Quello da cui riceve il branch corrente. Senza un'indicazione è l'unico che c'è, o `origin`, come per git.
    pub fn current(&self) -> Option<&Remote> {
        let followed = self.current.as_deref().and_then(|name| self.named(name));
        let only = || self.all.first().filter(|_| self.all.len() == 1);
        followed.or_else(only).or_else(|| self.named("origin"))
    }

    /// Quello a cui invia il branch corrente.
    pub fn for_sending(&self) -> Option<&Remote> {
        let named = self.sending.as_deref().and_then(|name| self.named(name));
        named.or_else(|| self.current())
    }
}

pub async fn read_remotes(git: &Git, repository: &RepositoryLayout) -> Result<Remotes, GitError> {
    let (settings, head) =
        tokio::try_join!(read_settings(git, repository), read_head(git, repository))?;
    let branch = match &head {
        Head::Branch { name, .. } | Head::Unborn { name } => Some(name),
        Head::Detached { .. } => None,
    };
    let last = |key: &str| {
        let found = settings.iter().rfind(|setting| setting.key == key);
        found.map(|setting| setting.value.clone())
    };
    let own = |name: &str| last(&format!("branch.{}.{name}", branch?));
    Ok(Remotes {
        all: remotes_in(&settings, git.version() >= GitVersion::CLEARING_ADDRESSES),
        current: own("remote"),
        sending: own("pushremote").or_else(|| last("remote.pushdefault")),
    })
}

/// Impostazioni di un remoto.
#[derive(Default)]
struct Written<'a> {
    urls: Vec<&'a str>,
    push_urls: Vec<&'a str>,
    updates_branches: bool,
}

/// Con `can_clear` un indirizzo vuoto cancella quelli scritti prima, per esempio per tutti i repository: prima della
/// 2.46 git li usava lo stesso.
fn remotes_in(settings: &[Setting], can_clear: bool) -> Vec<Remote> {
    let mut remotes: BTreeMap<&str, Written<'_>> = BTreeMap::new();
    for setting in settings {
        let ("remote", Some(name), key) = split(&setting.key) else {
            continue;
        };
        let remote = remotes.entry(name).or_default();
        let places = match key {
            "url" => &mut remote.urls,
            "pushurl" => &mut remote.push_urls,
            "fetch" => {
                remote.updates_branches |= writes_branches(&setting.value);
                continue;
            }
            _ => continue,
        };
        match setting.value.as_str() {
            "" if can_clear => places.clear(),
            "" => {}
            url => places.push(url),
        }
    }
    let known = remotes.into_iter().filter_map(|(name, remote)| {
        let Written {
            urls,
            push_urls,
            updates_branches,
        } = remote;
        // Per ricevere git usa il primo, per inviare tutti: quelli fatti apposta, se ce ne sono.
        let sends_to = if push_urls.is_empty() {
            &urls
        } else {
            &push_urls
        };
        Some(Remote {
            name: name.to_owned(),
            url: without_passwords(urls.first()?),
            sends_to: sends_to.iter().map(|url| without_passwords(url)).collect(),
            sends_elsewhere: *sends_to != urls[..1],
            updates_branches,
        })
    });
    known.collect()
}

/// Vero per una regola come `+refs/*:refs/*`, che non tiene da parte ciò che arriva. Con i tag si perderebbero quelli
/// dell'utente: se nel remoto non ci sono, `fetch.prune` li elimina.
pub(crate) fn writes_branches(rule: &str) -> bool {
    let place = rule.split_once(':').map(|(_, place)| place);
    place.is_some_and(|place| !place.is_empty() && !place.starts_with("refs/remotes/"))
}
