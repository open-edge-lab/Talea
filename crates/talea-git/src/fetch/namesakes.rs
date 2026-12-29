//! Dove il disco non distingue le maiuscole due branch di un remoto, come `Main` e `main`, sono lo stesso file:
//! scaricandoli tutti e due ognuno prende il posto dell'altro, e poi git si rifiuta di aggiornarli. Chiunque possa
//! creare un branch potrebbe così far passare i suoi commit per quelli di un altro. Se ne scarica uno solo.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::ReferenceName;

use super::download::Download;
use crate::error::GitError;
use crate::kept_apart::KnownBranches;
use crate::named_references::NamedReference;
use crate::references::read_references;
use crate::work_file::{IS_CASE_IGNORED, folded};

/// Ciò che si è imparato dei branch di ogni remoto, da quando il repository è aperto.
#[derive(Debug, Default)]
pub struct Namesakes(Mutex<BTreeMap<String, Learned>>);

#[derive(Debug, Default)]
struct Learned {
    /// I branch che si scaricano, come li chiama il remoto. Si cercano per come li vede il disco.
    names: BTreeMap<String, String>,
    /// Nomi completi di quelli che non si scaricano: ce n'è un altro, che per il disco ha lo stesso nome.
    left_out: BTreeSet<String>,
    /// Nomi che qui sono scritti in un altro modo senza che ce ne siano due: di solito la loro cartella c'era già.
    harmless: BTreeSet<String>,
}

impl Namesakes {
    /// Vero se si sa già quali branch ha un remoto, o se non serve saperlo.
    pub(super) fn are_known(&self, remote: &str) -> bool {
        !IS_CASE_IGNORED || self.lock().contains_key(remote)
    }

    pub(super) fn leave_out(&self, remote: &str, reference: &str) -> bool {
        let learned = self.lock();
        let learned = learned.get(remote);
        learned.is_some_and(|learned| learned.left_out.contains(reference))
    }

    /// Regole che tengono fuori quelli di troppo. `needed` si scarica comunque.
    pub(super) fn rules(&self, remote: &str, needed: Option<&str>) -> Vec<String> {
        let learned = self.lock();
        let left_out = learned.get(remote).into_iter().flat_map(|it| &it.left_out);
        let left_out = left_out.filter(|name| Some(name.as_str()) != needed);
        left_out.map(|name| format!("^{name}")).collect()
    }

    /// Vero se il disco può aver confuso due branch: fra quelli che c'erano già, e quelli che git ha appena scritto.
    pub(super) fn are_confused(
        &self,
        remote: &str,
        known: &KnownBranches,
        written: &[&str],
    ) -> bool {
        if !IS_CASE_IGNORED {
            return false;
        }
        let learned = self.lock();
        let learned = learned.get(remote);
        let mut here = BTreeMap::new();
        let mut is_another = |name| {
            let place = folded(name);
            let told = learned.and_then(|learned| learned.names.get(&place));
            let met = here.insert(place, name);
            told.map(String::as_str)
                .or(met)
                .is_some_and(|other| other != name)
        };
        let is_harmless =
            |name: &str| learned.is_some_and(|learned| learned.harmless.contains(name));
        let mut is_confused = false;
        for name in known.keys().filter_map(|name| own_name(remote, name)) {
            is_confused |= is_another(name) && !is_harmless(name);
        }
        for name in written.iter().filter_map(|name| inside(remote, name)) {
            is_confused |= is_another(name);
        }
        is_confused
    }

    /// Ricorda i branch appena arrivati, che il disco distingue dagli altri.
    pub(super) fn learn(&self, remote: &str, written: &[&str]) {
        if let Some(learned) = self.lock().get_mut(remote) {
            for name in written.iter().filter_map(|name| inside(remote, name)) {
                let names = &mut learned.names;
                names.entry(folded(name)).or_insert_with(|| name.to_owned());
            }
        }
    }

    /// Sceglie quali tenere fra quelli che ci sono nel remoto, e libera il posto che un altro può aver preso. `main` è
    /// il suo branch principale, se si sa. Vero se scaricando di nuovo cambierebbe qualcosa.
    pub(super) async fn sort_out(
        &self,
        download: &Download<'_>,
        main: Option<&ReferenceName>,
        names: &BTreeSet<&str>,
        written: &[&str],
    ) -> Result<bool, GitError> {
        if !IS_CASE_IGNORED {
            return Ok(false);
        }
        let (remote, known) = (download.remote, download.network.known());
        let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for name in names {
            groups.entry(folded(name)).or_default().push(name);
        }
        let own_names = known.keys().filter_map(|name| own_name(remote, name));
        let here: Vec<_> = own_names.collect();
        let arrived = written.iter().filter_map(|name| inside(remote, name));
        let there: Vec<_> = here.iter().copied().chain(arrived).collect();
        let mut fresh = Learned::default();
        let mut has_cleared = false;
        let mut followed = None;
        for (place, group) in groups {
            let followed = match &followed {
                _ if group.len() < 2 => &BTreeSet::new(),
                Some(followed) => followed,
                None => followed.insert(read_followed_names(download).await?),
            };
            // Quello con cui l'utente lavora, o che almeno c'era già: un altro può averlo creato chiunque, apposta.
            let kept = group.iter().copied().max_by_key(|name| {
                let is_main = main.is_some_and(|main| main.as_str() == *name);
                let is_lowercase = name.to_lowercase() == *name;
                let is_followed = followed.contains(*name);
                (is_followed, is_main, here.contains(name), is_lowercase)
            });
            let Some(kept) = kept else {
                continue;
            };
            let others: Vec<_> = group.into_iter().filter(|name| *name != kept).collect();
            if !others.is_empty() {
                let is_taken = |name: &&str| *name != kept && folded(name) == place;
                if there.iter().any(is_taken) {
                    clear(download, kept, &others).await?;
                    has_cleared = true;
                }
                tracing::warn!(
                    remote,
                    kept,
                    ?others,
                    "this disk cannot tell these branches apart"
                );
            }
            let others = others.into_iter().filter_map(ReferenceName::parse);
            let others = others.map(|name| NamedReference::branch(&name));
            fresh.left_out.extend(others);
            fresh.names.insert(place, kept.to_owned());
        }
        let is_spelled_otherwise = |name: &&&str| {
            let told = fresh.names.get(&folded(name));
            told.is_some_and(|told| told != **name)
        };
        let harmless = here.iter().filter(is_spelled_otherwise);
        fresh.harmless = harmless.map(|name| (*name).to_owned()).collect();
        let mut learned = self.lock();
        let learned = learned.entry(remote.to_owned()).or_default();
        let has_more = !fresh.left_out.is_subset(&learned.left_out);
        *learned = fresh;
        Ok(has_cleared || has_more)
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Learned>> {
        // Ogni voce si sostituisce tutta insieme.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `main`, per `refs/remotes/origin/main`.
fn own_name<'a>(remote: &str, name: &'a str) -> Option<&'a str> {
    inside(remote, name.strip_prefix("refs/remotes/")?)
}

/// `main`, per `origin/main`.
fn inside<'a>(remote: &str, name: &'a str) -> Option<&'a str> {
    name.strip_prefix(remote)?.strip_prefix('/')
}

/// Branch del remoto che ne segue uno locale.
async fn read_followed_names(download: &Download<'_>) -> Result<BTreeSet<String>, GitError> {
    let references = read_references(download.git.reader(), download.repository).await?;
    let followed = references.branches.iter();
    let followed =
        followed.filter_map(|branch| inside(download.remote, branch.upstream.as_deref()?));
    Ok(followed.map(str::to_owned).collect())
}

/// Toglie il file che i branch dello stesso nome si contendono, e rimette `kept` dov'era prima di collegarsi.
async fn clear(download: &Download<'_>, kept: &str, others: &[&str]) -> Result<(), GitError> {
    let Download {
        git,
        repository,
        remote,
        network,
    } = download;
    let full = |name: &str| format!("refs/remotes/{remote}/{name}");
    for name in others {
        let there = NamedReference::read(git.reader(), repository, full(name)).await?;
        if there.exists() {
            let nothing = NamedReference::missing(full(name));
            nothing.restore(git, repository, &there).await?;
        }
    }
    let Some(before) = network.known().get(&full(kept)) else {
        return Ok(());
    };
    let now = NamedReference::read(git.reader(), repository, full(kept)).await?;
    if now.commit() == Some(*before) {
        return Ok(());
    }
    let before = NamedReference::at(full(kept), *before);
    before.restore(git, repository, &now).await
}

#[cfg(test)]
mod tests {
    use talea_core::CommitId;

    use super::{IS_CASE_IGNORED, KnownBranches, Learned, Namesakes};

    fn known(names: &[&str]) -> KnownBranches {
        let commit = CommitId::parse(&"a".repeat(40)).unwrap();
        let full = |name: &&str| (format!("refs/remotes/{name}"), commit);
        names.iter().map(full).collect()
    }

    #[test]
    fn a_name_in_other_letters_is_noticed() {
        let known = known(&["origin/main", "origin/Other/x"]);
        let namesakes = Namesakes::default();
        for (written, is_noticed) in [
            (&["origin/main"][..], false),
            (&["origin/Main"], true),
            (&["origin/other/x"], true),
            (&["origin/other/y"], false),
            (&["fork/Main"], false),
            (&["origin/A", "origin/a"], true),
        ] {
            let found = namesakes.are_confused("origin", &known, written);
            assert_eq!(found, is_noticed && IS_CASE_IGNORED, "{written:?}");
        }
    }

    /// La cartella `Other` c'era già: `other/x` qui si vede come `Other/x`.
    #[test]
    fn a_folder_in_other_letters_is_asked_about_once() {
        let known = known(&["origin/Other/x"]);
        let namesakes = Namesakes::default();
        let learned = Learned {
            names: [("other/x".to_owned(), "other/x".to_owned())].into(),
            harmless: ["Other/x".to_owned()].into(),
            ..Learned::default()
        };
        namesakes.lock().insert("origin".to_owned(), learned);
        let is_noticed = |written| namesakes.are_confused("origin", &known, written);
        assert!(!is_noticed(&["origin/other/x"]));
        // Adesso sono davvero due.
        assert_eq!(is_noticed(&["origin/Other/x"]), IS_CASE_IGNORED);
        namesakes.learn("origin", &["origin/other/z"]);
        assert_eq!(is_noticed(&["origin/OTHER/Z"]), IS_CASE_IGNORED);
    }
}
