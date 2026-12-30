//! Quali tag portare qui, fra quelli del remoto.
//!
//! Dove il disco non distingue le maiuscole `V1.0` prenderebbe il posto di `v1.0`, che può non essere ancora in nessun
//! remoto. Un tag dell'utente non si tocca mai, e fra due nuovi che si confondono non si sceglie.

use std::collections::BTreeMap;

use talea_core::WhyLeftOut;

use super::listed::{Listed, ListedTag};
use crate::remote_names::Room;
use crate::work_file::folded;

#[derive(Debug, Default)]
pub(super) struct ChosenTags {
    /// Quelli che qui non ci sono ancora, e hanno un posto tutto loro.
    pub new: BTreeMap<String, ListedTag>,
    pub left_out: BTreeMap<String, WhyLeftOut>,
}

/// `here` sono i nomi di quelli che ci sono già.
pub(super) fn choose_tags<'a>(
    listed: &'a Listed,
    here: impl Iterator<Item = &'a str>,
    room: Room,
) -> ChosenTags {
    let mut chosen = ChosenTags::default();
    for name in &listed.unreadable.tags {
        chosen.left_out.insert(name.clone(), WhyLeftOut::NotAllowed);
    }
    // Chi occupa ogni posto, e chi lo vorrebbe.
    let mut mine: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for name in here {
        mine.entry(folded(name)).or_default().push(name);
    }
    let mut arriving: BTreeMap<String, Vec<(&str, ListedTag)>> = BTreeMap::new();
    for (name, tag) in listed.tags() {
        if let Some(why) = room.refuses(name) {
            chosen.left_out.insert(name.to_owned(), why);
        } else {
            arriving.entry(folded(name)).or_default().push((name, tag));
        }
    }
    let first_at = |place: &str| {
        let own = mine.get(place).and_then(|names| names.first().copied());
        own.or_else(|| arriving.get(place)?.first().map(|(name, _)| *name))
    };
    for (place, group) in &arriving {
        let owners = mine.get(place).map(Vec::as_slice).unwrap_or_default();
        // Dove c'è un file non può esserci una cartella.
        let nested = || {
            let above = place
                .match_indices('/')
                .find_map(|(end, _)| first_at(&place[..end]));
            above.or_else(|| {
                let folder = format!("{place}/");
                let inside = |places: Option<&String>| {
                    let place = places.filter(|other| other.starts_with(&folder))?;
                    first_at(place)
                };
                let own = mine.range(folder.clone()..).next().map(|(place, _)| place);
                let new = arriving.range(folder.clone()..).next();
                inside(own).or_else(|| inside(new.map(|(place, _)| place)))
            })
        };
        for (name, tag) in group {
            if owners.contains(name) {
                continue;
            }
            let rival = group.iter().map(|(other, _)| *other);
            let mut rival = rival.filter(|other| other != name);
            let other = owners.first().copied().or_else(|| rival.next());
            match other.or_else(nested) {
                Some(other) => {
                    let other = other.to_owned();
                    let why = WhyLeftOut::SameFile { other };
                    chosen.left_out.insert((*name).to_owned(), why);
                }
                None => {
                    chosen.new.insert((*name).to_owned(), *tag);
                }
            }
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use talea_core::WhyLeftOut;

    use super::super::listed::Listed;
    use super::{ChosenTags, choose_tags};
    use crate::remote_names::Room;
    use crate::work_file::IS_CASE_IGNORED;

    fn choose(there: &[&str], here: &[&str]) -> ChosenTags {
        let lines = there
            .iter()
            .map(|name| format!("{}\trefs/tags/{name}\n", "a".repeat(40)));
        let listed = Listed::parse(lines.collect::<String>().as_bytes());
        choose_tags(&listed, here.iter().copied(), Room::default())
    }

    fn told(chosen: &ChosenTags) -> Vec<String> {
        let told = chosen.left_out.iter().map(|(name, why)| match why {
            WhyLeftOut::SameFile { other } => format!("{name}: {other}"),
            other => format!("{name}: {other:?}"),
        });
        told.collect()
    }

    #[test]
    fn one_that_is_here_is_never_touched() {
        let chosen = choose(&["v1", "v2", "releases/v3"], &["v1", "own"]);
        assert_eq!(chosen.new.keys().collect::<Vec<_>>(), ["releases/v3", "v2"]);
        assert!(chosen.left_out.is_empty());
        // Dove c'è un file non può esserci una cartella, su ogni sistema.
        let chosen = choose(&["own/x", "a", "z"], &["own", "a/b"]);
        assert_eq!(chosen.new.keys().collect::<Vec<_>>(), ["z"]);
        assert_eq!(told(&chosen), ["a: a/b", "own/x: own"]);
    }

    #[test]
    fn nobody_is_chosen_between_two_that_look_the_same() {
        if !IS_CASE_IGNORED {
            return;
        }
        let there = ["V1", "v1", "V2", "v2", "V3", "V4", "v4/x", "v5"];
        let chosen = choose(&there, &["v1", "v3"]);
        assert_eq!(chosen.new.keys().collect::<Vec<_>>(), ["v5"]);
        let expected = [
            "V1: v1", "V2: v2", "V3: v3", "V4: v4/x", "v2: V2", "v4/x: V4",
        ];
        assert_eq!(told(&chosen), expected);
    }

    #[cfg(windows)]
    #[test]
    fn a_strange_name_does_not_stop_the_others() {
        let chosen = choose(&["aux", "v9\u{a0}x", "v1", "a..b"], &[]);
        assert_eq!(chosen.new.keys().collect::<Vec<_>>(), ["v1", "v9\u{a0}x"]);
        assert_eq!(told(&chosen), ["a..b: NotAllowed", "aux: NotAllowed"]);
    }
}
