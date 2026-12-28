//! Remoti di un repository.

mod changing;

use std::collections::BTreeMap;

use talea_core::{Head, Remote, RepositoryLayout};

pub use self::changing::{
    RemoteBranches, add_remote, change_remote_url, follow_branch, read_remote_branches,
    remove_remote, rename_remote, track_remote_branch,
};
use crate::error::GitError;
use crate::head::read_head;
use crate::runner::Git;
use crate::settings::{Setting, read_settings, split};
use crate::text::without_passwords;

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
        all: remotes_in(&settings),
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

fn remotes_in(settings: &[Setting]) -> Vec<Remote> {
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
        // Uno vuoto cancella quelli scritti prima, per esempio per tutti i repository.
        match setting.value.as_str() {
            "" => places.clear(),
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
            updates_branches,
        })
    });
    known.collect()
}

/// Vero per una regola come `+refs/*:refs/*`, che non tiene da parte ciò che arriva.
pub(crate) fn writes_branches(rule: &str) -> bool {
    let place = rule.split_once(':').map(|(_, place)| place);
    let is_apart = |place: &str| {
        let apart = ["refs/remotes/", "refs/tags/"];
        place.is_empty() || apart.iter().any(|apart| place.starts_with(apart))
    };
    place.is_some_and(|place| !is_apart(place))
}

#[cfg(test)]
mod tests {
    use super::{Remotes, remotes_in};
    use crate::settings::Setting;

    fn written(settings: &[(&str, &str)]) -> Vec<Setting> {
        let settings = settings.iter().map(|(key, value)| Setting {
            key: (*key).to_owned(),
            value: (*value).to_owned(),
            is_from_repository: true,
        });
        settings.collect()
    }

    #[test]
    fn remotes_are_read_without_their_passwords() {
        let settings = written(&[
            ("remote.origin.url", "https://me:secret@example.com/a.git"),
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ("remote.origin.url", "https://second.example.com/a.git"),
            ("remote.a.b/c.url", "git@example.com:a.git"),
            ("remote.a.b/c.pushurl", "/srv/a.git"),
            ("remote.a.b/c.fetch", "+refs/*:refs/*"),
            ("remote.only-rules.fetch", "+refs/heads/*:refs/x/*"),
            ("remote.gone.url", "https://gone.example.com"),
            ("remote.gone.url", ""),
            ("remote.pushdefault", "origin"),
        ]);
        let remotes = remotes_in(&settings).into_iter().map(|remote| {
            let sends_to = remote.sends_to.join(" ");
            format!(
                "{} {} [{sends_to}] {}",
                remote.name, remote.url, remote.updates_branches
            )
        });
        assert_eq!(
            remotes.collect::<Vec<_>>(),
            [
                "a.b/c git@example.com:a.git [/srv/a.git] true",
                "origin https://***@example.com/a.git [https://***@example.com/a.git https://second.example.com/a.git] false",
            ]
        );
    }

    #[test]
    fn the_current_remote_is_the_one_git_would_use() {
        let known = |names: &[&str], current: Option<&str>| {
            let keys = names.iter().map(|name| format!("remote.{name}.url"));
            let keys: Vec<_> = keys.collect();
            let settings: Vec<_> = keys.iter().map(|key| (key.as_str(), "a.git")).collect();
            let remotes = Remotes {
                all: remotes_in(&written(&settings)),
                current: current.map(str::to_owned),
                sending: Some("fork".to_owned()),
            };
            let name = |remote: &talea_core::Remote| remote.name.clone();
            if names.contains(&"fork") {
                assert_eq!(remotes.for_sending().map(name).unwrap(), "fork");
            } else {
                assert_eq!(remotes.for_sending(), remotes.current());
            }
            remotes.current().map(name)
        };
        assert_eq!(known(&["origin", "fork"], Some("fork")).unwrap(), "fork");
        assert_eq!(known(&["origin", "fork"], Some(".")).unwrap(), "origin");
        assert_eq!(known(&["fork"], None).unwrap(), "fork");
        assert_eq!(known(&["a", "b"], None), None);
        assert_eq!(known(&[], Some("origin")), None);
    }
}
