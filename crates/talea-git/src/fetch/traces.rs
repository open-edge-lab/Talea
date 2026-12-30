//! Nomi nuovi che ricordano dei commit, come `topic-1a2b3c4`, quando il branch che ci portava perde il suo posto.

use std::collections::{BTreeMap, BTreeSet};

use super::displaced::{Displaced, Remains};
use super::download::{Download, Look};
use super::removing::{Leaving, Removal};
use crate::error::GitError;
use crate::known_commits::{read_present, read_unreachable};
use crate::known_references::{BRANCHES, KnownReferences, TAGS};
use crate::object_id::ObjectId;
use crate::reference_changes::ReferenceChange;
use crate::work_file::folded;

/// Una traccia da scrivere.
struct Trace<'b> {
    object: ObjectId,
    /// Il branch che si può togliere solo dopo averla scritta. Manca se al suo posto c'è già altro.
    branch: Option<&'b str>,
}

/// Chi non conta quando si cerca se un commit si raggiunge ancora.
struct Passing<'a> {
    /// Quelli che stanno per sparire, con il nome completo.
    leaving: BTreeSet<String>,
    /// I posti dei branch che domani possono portare altrove.
    moving: &'a BTreeSet<String>,
}

impl Download<'_> {
    /// Scrive un nome nuovo per ognuno che è l'ultimo a portare a qualche commit. Restituisce anche chi deve restare
    /// dov'è, perché non ci si è riusciti.
    pub(super) async fn leave_traces<'b>(
        &self,
        leaving: &Leaving<'b>,
        here: &KnownReferences,
        look: &Look,
        moving: &BTreeSet<String>,
    ) -> Result<(BTreeMap<String, ObjectId>, BTreeSet<&'b str>), GitError> {
        let start = self.start_of_names();
        let mut traces = self.choose_traces(leaving, here, look, moving).await?;
        let changes = traces.iter().map(|(name, trace)| ReferenceChange::Create {
            name: format!("{start}{name}"),
            to: trace.object,
        });
        let unwritten = self.change(changes.collect()).await;
        let mut staying = BTreeSet::new();
        for change in unwritten.all() {
            let unwritten = traces.remove(&change.name()[start.len()..]);
            staying.extend(unwritten.and_then(|trace| trace.branch));
        }
        let written = traces.into_iter();
        let written = written.map(|(name, trace)| (name, trace.object));
        Ok((written.collect(), staying))
    }

    async fn choose_traces<'b>(
        &self,
        leaving: &Leaving<'b>,
        here: &KnownReferences,
        look: &Look,
        moving: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, Trace<'b>>, GitError> {
        let start = self.start_of_names();
        let names = leaving.displaced.iter().map(|branch| branch.name);
        let passing = Passing {
            leaving: names.map(|name| format!("{start}{name}")).collect(),
            moving,
        };
        let leaving_a_trace = |branch: &&Displaced<'_>| branch.remains == Remains::Trace;
        let branches = leaving.displaced.iter().filter(leaving_a_trace);
        let there: BTreeSet<_> = branches.clone().map(|branch| branch.object).collect();
        let needed = self.find_last(&there, &passing, &BTreeSet::new()).await?;
        // Di quelli di prima a git può non essere rimasto nulla.
        let before = leaving.overwritten.iter().map(|(_, object)| *object);
        let before = self.keep_present(before.collect()).await?;
        let lost = self.find_last(&before, &passing, &there).await?;
        let mut taken: BTreeMap<_, _> = here
            .branches_of(self.remote)
            .map(|(name, object)| (folded(name), Some(object)))
            .chain(look.listed.names().map(|name| (folded(name), None)))
            .collect();
        let mut traces = BTreeMap::new();
        for branch in branches.filter(|branch| needed.contains(&branch.object)) {
            // Il disco può scriverlo come un altro.
            let known = look.known_at(branch.name, branch.object);
            let name = known.as_ref().map_or(branch.name, |owner| &owner.name);
            let trace = Trace {
                object: branch.object,
                branch: Some(branch.name),
            };
            traces.extend(name_trace(name, trace.object, &mut taken).map(|name| (name, trace)));
        }
        let overwritten = leaving.overwritten.iter();
        for (name, object) in overwritten.filter(|(_, object)| lost.contains(object)) {
            let trace = Trace {
                object: *object,
                branch: None,
            };
            traces.extend(name_trace(name, trace.object, &mut taken).map(|name| (name, trace)));
        }
        Ok(traces)
    }

    /// Toglie i nomi nuovi di cui non c'è più bisogno, perché a quei commit ora porta un branch appena scritto.
    pub(super) async fn drop_useless(&self, removal: &Removal) -> Result<(), GitError> {
        let (start, traces) = (self.start_of_names(), &removal.traces);
        let passing = Passing {
            leaving: traces.keys().map(|name| format!("{start}{name}")).collect(),
            moving: &removal.moving,
        };
        let objects = traces.values().copied().collect();
        let needed = self.find_last(&objects, &passing, &BTreeSet::new()).await?;
        let useless = traces.iter().filter(|(_, object)| !needed.contains(object));
        let changes = useless.map(|(name, _)| ReferenceChange::Remove {
            name: format!("{start}{name}"),
        });
        self.change(changes.collect()).await;
        Ok(())
    }

    async fn keep_present(
        &self,
        objects: BTreeSet<ObjectId>,
    ) -> Result<BTreeSet<ObjectId>, GitError> {
        if objects.is_empty() {
            return Ok(objects);
        }
        read_present(self.git.reader(), self.repository, &objects).await
    }

    /// Fra questi, quelli che non si raggiungono da nessun posto che resta, né dagli `others`. Un branch qualunque del
    /// remoto non è uno che resta: chi vuole far sparire un commit può crearne uno che ci porta, e poi spostarlo.
    async fn find_last(
        &self,
        objects: &BTreeSet<ObjectId>,
        passing: &Passing<'_>,
        others: &BTreeSet<ObjectId>,
    ) -> Result<BTreeSet<ObjectId>, GitError> {
        if objects.is_empty() {
            return Ok(BTreeSet::new());
        }
        let (git, repository) = (self.git.reader(), self.repository);
        let all = KnownReferences::read(git, repository, &["refs/"]).await?;
        let start = self.start_of_names();
        let mains: BTreeSet<_> = all.mains().collect();
        let is_lasting = |name: &str| match name.strip_prefix(&start) {
            Some(branch) => !passing.moving.contains(&folded(branch)),
            // Degli altri remoti, qui, si sa solo qual è il principale.
            None => name.starts_with(BRANCHES) || name.starts_with(TAGS) || mains.contains(name),
        };
        let staying = all
            .all()
            .filter(|(name, _)| is_lasting(name) && !passing.leaving.contains(*name))
            .map(|(_, object)| object);
        read_unreachable(
            git,
            repository,
            objects,
            staying.chain(others.iter().copied()),
        )
        .await
    }
}

/// Un nome che non ha nessuno, né qui né nel remoto, e che non è nemmeno una cartella. Niente se quella traccia c'è
/// già.
fn name_trace(
    name: &str,
    object: ObjectId,
    taken: &mut BTreeMap<String, Option<ObjectId>>,
) -> Option<String> {
    /// Uno più lungo può non starci.
    const LONGEST: usize = 60;
    let commit: String = object.to_string().chars().take(7).collect();
    let name = name.replace('/', "-");
    let name: String = name.chars().take(LONGEST).collect();
    let first = format!("{name}-{commit}");
    let others = (2..).map(|number| format!("{first}-{number}"));
    for name in [first.clone()].into_iter().chain(others) {
        let place = folded(&name);
        match taken.get(&place) {
            Some(known) if *known == Some(object) => return None,
            Some(_) => {}
            None => {
                let folder = format!("{place}/");
                let next = taken.range(folder.clone()..).next();
                if next.is_none_or(|(place, _)| !place.starts_with(&folder)) {
                    taken.insert(place, Some(object));
                    return Some(name);
                }
            }
        }
    }
    None
}
