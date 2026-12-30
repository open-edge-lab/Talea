//! Ciò che si sa dei branch di un remoto.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::WhyLeftOut;

use crate::work_file::folded;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Learned {
    /// Di chi è ogni posto. Un posto è un nome come lo vede il disco.
    pub(super) owners: BTreeMap<String, Owner>,
    /// I branch che non si scaricano, come li chiama il remoto.
    pub(super) left_out: BTreeMap<String, WhyLeftOut>,
    /// Quelli che restano fuori per colpa di un altro, sotto al posto che vorrebbero: così si trovano subito anche se
    /// sono migliaia.
    rivals: BTreeMap<String, BTreeSet<String>>,
    /// I tag che git ha provato a scrivere sopra altri, l'ultima volta.
    pub(super) left_out_tags: BTreeMap<String, WhyLeftOut>,
}

/// Il branch a cui tocca un posto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Owner {
    /// Il nome che ha nel remoto.
    pub name: String,
    /// Falso se nel remoto non lo si è mai visto con questo nome: è solo ciò che si è trovato qui.
    pub is_sure: bool,
}

impl Learned {
    /// A chi tocca il posto di questo nome.
    pub fn owner_at(&self, name: &str) -> Option<&Owner> {
        self.owners.get(&folded(name))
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

    /// Il nome che aveva nel remoto chi sta in questo posto, se lo si sa.
    pub fn sure_name_at(&self, name: &str) -> Option<&str> {
        let owner = self.owner_at(name).filter(|owner| owner.is_sure);
        owner.map(|owner| owner.name.as_str())
    }

    pub fn left_out(&self) -> &BTreeMap<String, WhyLeftOut> {
        &self.left_out
    }

    pub fn left_out_tags(&self) -> &BTreeMap<String, WhyLeftOut> {
        &self.left_out_tags
    }

    pub fn leave_out_tags(&mut self, tags: BTreeMap<String, WhyLeftOut>) {
        self.left_out_tags = tags;
    }

    pub fn leave_out(&mut self, name: &str, why: WhyLeftOut) {
        self.let_in(name);
        if is_about_another(&why) {
            let rivals = self.rivals.entry(folded(name)).or_default();
            rivals.insert(name.to_owned());
        }
        self.left_out.insert(name.to_owned(), why);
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

    /// Vero se il posto di questo nome non è di nessuno, perché più branch se lo contendono.
    pub fn is_contested(&self, name: &str) -> bool {
        self.owner_at(name).is_none() && self.has_rivals(name)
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
    pub fn own(&mut self, name: &str) {
        let owner = Owner {
            name: name.to_owned(),
            is_sure: true,
        };
        self.owners.insert(folded(name), owner);
        self.let_in(name);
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

/// Vero se resta fuori per colpa di un altro branch.
fn is_about_another(why: &WhyLeftOut) -> bool {
    matches!(
        why,
        WhyLeftOut::SameFile { .. } | WhyLeftOut::InPlaceOf { .. }
    )
}
