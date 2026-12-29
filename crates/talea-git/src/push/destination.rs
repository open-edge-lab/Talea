//! Dove va un branch locale quando lo si invia.

use talea_core::{ReferenceName, RemotePlace, RepositoryLayout};

use crate::error::GitError;
use crate::following::{Followed, read_followed};
use crate::named_references::NamedReference;
use crate::runner::{ChangingGit, Git};
use crate::settings::{Setting, read_settings};

/// Dove l'utente ha detto di inviare un branch, se nel remoto ha un altro nome. Git non ha un posto in cui ricordarlo,
/// e ignora le impostazioni con un trattino.
const CHOSEN: &str = "talea-push";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushDestination {
    Known(RemotePlace),
    /// Decide l'utente. Il branch non è mai stato inviato, oppure ne segue uno con un altro nome: di solito perché è
    /// nato da lì, e i suoi commit non devono finirci senza che lui lo sappia.
    Undecided {
        followed: Option<RemotePlace>,
        /// Remoto a cui si invia di solito, se è indicato.
        remote: Option<String>,
    },
}

pub async fn read_destination(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &str,
) -> Result<PushDestination, GitError> {
    let (settings, followed) = tokio::try_join!(
        read_settings(git, repository),
        read_followed(git, repository, branch),
    )?;
    let destination = choose(&settings, followed, branch);
    let PushDestination::Known(place) = &destination else {
        return Ok(destination);
    };
    if settings_for(&settings, branch).push_remote.as_ref() != Some(&place.remote) {
        return Ok(destination);
    }
    // Riceve da un remoto e invia a un altro: solo se c'è già stato, il branch ha un posto suo.
    let tracking = format!("refs/remotes/{}/{}", place.remote, place.name);
    let tracking = NamedReference::read(git, repository, tracking).await?;
    if tracking.commit().is_some() {
        return Ok(destination);
    }
    Ok(PushDestination::Undecided {
        followed: None,
        remote: Some(place.remote.clone()),
    })
}

/// Ciò che la configurazione dice degli invii di un branch.
#[derive(Debug, Default)]
struct PushSettings {
    /// Remoto a cui inviare, se non è quello da cui si riceve.
    push_remote: Option<String>,
    /// Vero se l'utente vuole che si invii sempre dove si riceve, qualunque sia il nome.
    goes_where_it_follows: bool,
    chosen: Option<String>,
}

fn settings_for(settings: &[Setting], branch: &str) -> PushSettings {
    let last = |key: &str| {
        let found = settings.iter().rfind(|setting| setting.key == key);
        found.map(|setting| setting.value.clone())
    };
    let own = |name: &str| last(&format!("branch.{branch}.{name}"));
    let way = last("push.default");
    PushSettings {
        push_remote: own("pushremote").or_else(|| last("remote.pushdefault")),
        goes_where_it_follows: way.is_some_and(|way| ["upstream", "tracking"].contains(&&*way)),
        chosen: own(CHOSEN),
    }
}

fn choose(settings: &[Setting], followed: Option<Followed>, branch: &str) -> PushDestination {
    let PushSettings {
        push_remote,
        goes_where_it_follows,
        chosen,
    } = settings_for(settings, branch);
    let followed = followed.and_then(|followed| {
        let name = ReferenceName::parse(followed.branch_name()?)?;
        let remote = followed.remote?;
        Some(RemotePlace { remote, name })
    });
    match (push_remote, followed) {
        (Some(remote), followed) if followed.as_ref().is_none_or(|to| to.remote != remote) => {
            let chosen = chosen.and_then(|chosen| {
                let name = chosen.strip_prefix(&remote)?.strip_prefix('/')?;
                ReferenceName::parse(name)
            });
            match chosen.or_else(|| ReferenceName::parse(branch)) {
                Some(name) => PushDestination::Known(RemotePlace { remote, name }),
                None => PushDestination::Undecided {
                    followed: None,
                    remote: Some(remote),
                },
            }
        }
        (_, Some(place)) => {
            let is_chosen = chosen == Some(described(&place));
            if place.name.as_str() == branch || goes_where_it_follows || is_chosen {
                PushDestination::Known(place)
            } else {
                let remote = Some(place.remote.clone());
                let followed = Some(place);
                PushDestination::Undecided { followed, remote }
            }
        }
        (remote, None) => PushDestination::Undecided {
            followed: None,
            remote,
        },
    }
}

fn described(place: &RemotePlace) -> String {
    format!("{}/{}", place.remote, place.name)
}

/// Ricorda che l'utente ha scelto di inviare un branch in un posto con un altro nome.
pub async fn remember_destination(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &str,
    place: &RemotePlace,
) -> Result<(), GitError> {
    let key = format!("branch.{branch}.{CHOSEN}");
    let arguments = ["--local", "--replace-all", &key, &described(place)];
    let change = git.change(repository, "config", arguments);
    change.without_stage().run().await.map(drop)
}

/// Vero se il branch invia a `remote`, ma per configurazione riceve da un altro: deve continuare a seguire quello.
pub async fn keeps_receiving_elsewhere(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &str,
    remote: &str,
) -> Result<bool, GitError> {
    let (settings, followed) = tokio::try_join!(
        read_settings(git, repository),
        read_followed(git, repository, branch),
    )?;
    let push_remote = settings_for(&settings, branch).push_remote;
    let source = followed.and_then(|followed| followed.remote);
    let receives_elsewhere = source.is_some_and(|source| source != remote);
    Ok(push_remote.as_deref() == Some(remote) && receives_elsewhere)
}

#[cfg(test)]
mod tests {
    use talea_core::{AnyBranch, ReferenceName, RemotePlace};

    use super::{PushDestination, choose};
    use crate::following::Followed;
    use crate::settings::Setting;

    fn place(remote: &str, name: &str) -> RemotePlace {
        RemotePlace {
            remote: remote.to_owned(),
            name: ReferenceName::parse(name).unwrap(),
        }
    }

    /// Dove va `topic`, che segue ciò che dice `followed`.
    fn decided(settings: &[(&str, &str)], followed: Option<(&str, &str)>) -> PushDestination {
        let settings = settings.iter().map(|(key, value)| Setting {
            key: (*key).to_owned(),
            value: (*value).to_owned(),
            is_from_repository: true,
        });
        let followed = followed.map(|(remote, name)| Followed {
            remote: Some(remote.to_owned()),
            reference: if name.starts_with("refs/") {
                name.to_owned()
            } else {
                format!("refs/heads/{name}")
            },
            tracking: AnyBranch::Remote {
                remote: ReferenceName::parse(remote).unwrap(),
                name: ReferenceName::parse(name).unwrap(),
            },
        });
        choose(&settings.collect::<Vec<_>>(), followed, "topic")
    }

    #[test]
    fn a_branch_goes_where_it_follows() {
        let to = PushDestination::Known(place("origin", "topic"));
        assert_eq!(decided(&[], Some(("origin", "topic"))), to);
        let nowhere = PushDestination::Undecided {
            followed: None,
            remote: None,
        };
        assert_eq!(decided(&[], None), nowhere);
        // Una richiesta non è un posto in cui inviare: con quel nome nascerebbe un branch.
        assert_eq!(decided(&[], Some(("origin", "refs/pull/12/head"))), nowhere);
    }

    /// `git switch --create topic origin/main` gli fa seguire `main`.
    #[test]
    fn commits_do_not_reach_another_branch_by_surprise() {
        let main = Some(("origin", "main"));
        let ask = PushDestination::Undecided {
            followed: Some(place("origin", "main")),
            remote: Some("origin".to_owned()),
        };
        assert_eq!(decided(&[], main), ask);
        assert_eq!(decided(&[("push.default", "simple")], main), ask);
        let other = ("branch.topic.talea-push", "origin/develop");
        assert_eq!(decided(&[other], main), ask);

        let to = PushDestination::Known(place("origin", "main"));
        assert_eq!(decided(&[("push.default", "upstream")], main), to);
        let chosen = ("branch.topic.talea-push", "origin/main");
        assert_eq!(decided(&[chosen], main), to);
    }

    #[test]
    fn a_fork_receives_what_comes_from_elsewhere() {
        let main = Some(("upstream", "main"));
        let own = ("branch.topic.pushremote", "fork");
        let everywhere = ("remote.pushdefault", "fork");
        for setting in [own, everywhere] {
            let to = PushDestination::Known(place("fork", "topic"));
            assert_eq!(decided(&[setting], main), to);
        }
        let chosen = ("branch.topic.talea-push", "fork/mine");
        let to = PushDestination::Known(place("fork", "mine"));
        assert_eq!(decided(&[everywhere, chosen], main), to);
        let same = PushDestination::Known(place("upstream", "topic"));
        let settings = [("remote.pushdefault", "upstream")];
        assert_eq!(decided(&settings, Some(("upstream", "topic"))), same);
    }
}
