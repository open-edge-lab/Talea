//! Ciò che si sa dei branch di un remoto.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{CommitId, WhyLeftOut};

use crate::object_id::ObjectId;
use crate::work_file::folded;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Learned {
    /// Vero se si è già letto tutto l'elenco del remoto: da allora un nome mai visto è nuovo.
    pub(super) is_listed: bool,
    /// Di chi è ogni posto. Un posto è un nome come lo vede il disco.
    pub(super) owners: BTreeMap<String, Owner>,
    /// I branch che non si scaricano, come li chiama il remoto.
    pub(super) left_out: BTreeMap<String, WhyLeftOut>,
    /// Quelli che vorrebbero un posto e non lo hanno, sotto a quel posto: così si trovano subito anche se sono
    /// migliaia.
    rivals: BTreeMap<String, BTreeSet<String>>,
    /// Posti dove c'è qualcosa di cui non si sa il nome, e che non si è potuto togliere.
    pub(super) unknown: BTreeSet<String>,
    /// Quelli che l'ultima volta si è provato a scrivere, senza riuscirci: la prossima vengono dopo gli altri.
    pub(super) failed: BTreeSet<String>,
    /// I tag che non si scaricano.
    pub(super) left_out_tags: BTreeMap<String, WhyLeftOut>,
    /// I tag di commit che qui non ci sono, e quali. Cercarli costa: lo si fa una volta sola.
    pub(super) absent_tags: BTreeMap<String, ObjectId>,
}

/// Il branch a cui tocca un posto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Owner {
    /// Il nome che ha nel remoto.
    pub name: String,
    /// Falso se nel remoto non lo si è mai visto con questo nome: è solo ciò che si è trovato qui.
    pub is_sure: bool,
    /// Dove lo ha visto Talea. Se qui si trova altrove, ce lo ha messo un altro programma.
    pub commit: Option<CommitId>,
    /// Dove lo aveva visto prima, dal più recente. Solo per chi è seguito da un branch locale.
    pub earlier: Vec<CommitId>,
}

impl Owner {
    /// Uno che si è solo trovato qui.
    pub fn seen(name: &str, commit: Option<CommitId>) -> Self {
        Self {
            name: name.to_owned(),
            is_sure: false,
            commit,
            earlier: Vec::new(),
        }
    }

    fn is_at(&mut self, commit: CommitId) {
        /// Chi non riceve da così tanto risponde a una domanda in più.
        const MOST: usize = 30;
        if self.commit == Some(commit) {
            return;
        }
        let before = self.commit.replace(commit);
        self.earlier.retain(|known| *known != commit);
        self.earlier.splice(..0, before);
        self.earlier.truncate(MOST);
    }
}

impl Learned {
    /// A chi tocca il posto di questo nome.
    pub fn owner_at(&self, name: &str) -> Option<&Owner> {
        self.owners.get(&folded(name))
    }

    pub fn is_listed(&self) -> bool {
        self.is_listed
    }

    pub fn note_list(&mut self) {
        self.is_listed = true;
    }

    /// Chi ha un posto.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.owners.values().map(|owner| owner.name.as_str())
    }

    /// Vero se nel remoto c'è, o c'era, un branch che si chiama proprio così, e qui il posto è suo.
    pub fn is_sure_of(&self, name: &str) -> bool {
        let owner = self.owner_at(name);
        owner.is_some_and(|owner| owner.is_sure && owner.name == name)
    }

    pub fn left_out(&self) -> &BTreeMap<String, WhyLeftOut> {
        &self.left_out
    }

    pub fn leave_out(&mut self, name: &str, why: WhyLeftOut) {
        self.let_in(name);
        if wants_a_place(&why) {
            let rivals = self.rivals.entry(folded(name)).or_default();
            rivals.insert(name.to_owned());
        }
        self.left_out.insert(name.to_owned(), why);
    }

    /// Dove deve stare questo nome c'è altro, che non si è potuto togliere: chi ci doveva andare aspetta. Se non si sa
    /// chi sia `other`, intanto lì non si vede nessuno.
    pub fn leave_place(&mut self, name: &str, other: Option<Owner>) {
        let place = folded(name);
        if let Some(owner) = self.owners.remove(&place) {
            self.leave_out(&owner.name, WhyLeftOut::NotWritten);
        }
        match other {
            Some(other) => {
                self.let_in(&other.name);
                self.owners.insert(place, other);
            }
            None => {
                self.unknown.insert(place);
            }
        }
    }

    /// Il posto è di nuovo libero, e non lo vuole nessuno.
    pub fn forget_seen(&mut self, name: &str) {
        let place = folded(name);
        if self.owners.get(&place).is_some_and(|owner| !owner.is_sure) {
            self.owners.remove(&place);
        }
    }

    pub fn has_failed(&self, name: &str) -> bool {
        self.failed.contains(name)
    }

    pub fn fail(&mut self, name: &str) {
        self.failed.insert(name.to_owned());
    }

    /// Il posto è suo, ma non si è riusciti a portarlo dove si trova nel remoto: è rimasto dov'era.
    pub fn stay_behind(&mut self, name: &str, commit: Option<CommitId>) {
        if let Some(owner) = self.owners.get_mut(&folded(name)) {
            owner.commit = commit;
            self.leave_out(name, WhyLeftOut::NotWritten);
        }
    }

    fn let_in(&mut self, name: &str) {
        if self.left_out.remove(name).is_some()
            && let Some(rivals) = self.rivals.get_mut(&folded(name))
        {
            rivals.remove(name);
        }
    }

    /// Vero se questo branch non si scarica perché qui si confonde con un altro.
    pub fn is_confused(&self, name: &str) -> bool {
        self.left_out.get(name).is_some_and(is_about_another)
    }

    /// Vero se il posto di questo nome non è di nessuno, perché più branch se lo contendono o perché non si è potuto
    /// liberare: di ciò che ci si trova non si sa il nome.
    pub fn is_contested(&self, name: &str) -> bool {
        self.owner_at(name).is_none() && (self.has_rivals(name) || self.is_unknown(name))
    }

    /// Vero se lì c'era qualcosa che non si era potuto togliere, e non si sa di chi sia.
    pub fn is_unknown(&self, name: &str) -> bool {
        self.unknown.contains(&folded(name))
    }

    /// Vero se un altro, che resta fuori, vorrebbe il posto di questo nome.
    pub fn has_rivals(&self, name: &str) -> bool {
        self.rivals_of(name).next().is_some()
    }

    /// Quelli che restano fuori, e vorrebbero il posto di questo nome.
    pub fn rivals_of(&self, name: &str) -> impl Iterator<Item = &str> {
        let rivals = self.rivals.get(&folded(name));
        rivals.into_iter().flatten().map(String::as_str)
    }

    /// Vero se dove c'è questo file, o questa cartella, deve stare un altro branch.
    pub fn is_in_the_way(&self, name: &str) -> bool {
        let place = folded(name);
        let folder = format!("{place}/");
        let mut inside = self.owners.range(folder.clone()..);
        let mut above = place.match_indices('/').map(|(end, _)| &place[..end]);
        inside
            .next()
            .is_some_and(|(place, _)| place.starts_with(&folder))
            || above.any(|folder| self.owners.contains_key(folder))
    }

    /// Un branch che nel remoto c'è, o che l'utente ci ha appena messo.
    pub fn own(&mut self, name: &str, commit: Option<CommitId>) {
        let known = self.owners.remove(&folded(name));
        let known = known.filter(|owner| owner.is_sure && owner.name == name);
        let mut owner = known.unwrap_or_else(|| Owner {
            is_sure: true,
            ..Owner::seen(name, None)
        });
        if let Some(commit) = commit {
            owner.is_at(commit);
        }
        self.owners.insert(folded(name), owner);
        self.let_in(name);
    }

    /// Vero se Talea ha visto proprio questo branch in quel commit.
    pub fn has_seen(&self, name: &str, commit: CommitId) -> bool {
        let owner = self.owner_at(name).filter(|owner| owner.name == name);
        owner.is_some_and(|owner| owner.commit == Some(commit) || owner.earlier.contains(&commit))
    }

    /// Un nome che si trova qui, e nel remoto no.
    pub fn saw(&mut self, name: &str, commit: Option<CommitId>) {
        self.owners.insert(folded(name), Owner::seen(name, commit));
    }

    /// Dove si trova qui un branch che il remoto non elenca: se poi si sposta, ci ha scritto un altro programma.
    pub fn found_at(&mut self, name: &str, commit: CommitId) {
        if let Some(owner) = self.owners.get_mut(&folded(name)) {
            owner.commit = Some(commit);
        }
    }

    /// Dove il disco distingue ogni nome basta sapere chi è rimasto fuori.
    pub fn disown_all(&mut self) {
        self.owners.clear();
        self.is_listed = false;
    }

    /// Dove si trovano adesso, secondo il remoto. Di quelli che si seguono resta il ricordo di dov'erano `before`.
    pub fn locate(
        &mut self,
        before: &Self,
        commit_of: impl Fn(&str) -> Option<CommitId>,
        is_followed: impl Fn(&str) -> bool,
    ) {
        for owner in self.owners.values_mut() {
            let known = before.owner_at(&owner.name);
            if let Some(known) = known.filter(|known| known.is_sure && known.name == owner.name) {
                owner.clone_from(known);
            }
            if let Some(commit) = commit_of(&owner.name) {
                owner.is_at(commit);
            }
            if !is_followed(&owner.name) {
                owner.earlier.clear();
            }
        }
    }

    /// Come mostrare dei branch di cui si sa solo come li scrive il disco. Niente per quelli da non mostrare: non si sa
    /// di chi siano, o ce n'è un altro nello stesso posto che ha il nome giusto.
    pub fn spell(&self, names: &[&str]) -> Vec<Option<String>> {
        let mut seen = BTreeSet::new();
        let all: BTreeSet<_> = names.iter().copied().collect();
        let is_exact = |owner: &Owner| all.contains(owner.name.as_str());
        let spelled = names.iter().map(|name| {
            let Some(owner) = self.owner_at(name) else {
                return (!self.is_contested(name)).then(|| (*name).to_owned());
            };
            if owner.name != *name && is_exact(owner) {
                return None;
            }
            // Dal terminale ne possono essere arrivati due nello stesso posto.
            seen.insert(folded(name)).then(|| owner.name.clone())
        });
        spelled.collect()
    }
}

/// Vero se il suo posto lo occupa altro, per ora o finché qualcuno non cambia nome.
fn wants_a_place(why: &WhyLeftOut) -> bool {
    is_about_another(why) || matches!(why, WhyLeftOut::NotWritten)
}

/// Vero se resta fuori per colpa di un altro branch.
fn is_about_another(why: &WhyLeftOut) -> bool {
    matches!(
        why,
        WhyLeftOut::SameFile { .. } | WhyLeftOut::InPlaceOf { .. }
    )
}
