//! Ciò che si sa dei tag di un remoto. Quali portare qui si decide a parte.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::WhyLeftOut;

use super::learned::Learned;
use crate::object_id::ObjectId;

impl Learned {
    pub fn left_out_tags(&self) -> &BTreeMap<String, WhyLeftOut> {
        &self.left_out_tags
    }

    pub fn leave_out_tags(&mut self, tags: BTreeMap<String, WhyLeftOut>) {
        self.left_out_tags = tags;
    }

    pub fn absent_tags(&self) -> &BTreeMap<String, ObjectId> {
        &self.absent_tags
    }

    pub fn remember_absent_tags(&mut self, tags: BTreeMap<String, ObjectId>) {
        self.absent_tags = tags;
    }

    /// Questi commit adesso ci sono.
    pub fn look_again_for_tags(&mut self, commits: &BTreeSet<ObjectId>) {
        self.absent_tags
            .retain(|_, target| !commits.contains(target));
    }

    /// Dei tag si decide a parte.
    pub fn keep_tags_of(&mut self, before: &Self) {
        self.left_out_tags.clone_from(&before.left_out_tags);
        self.absent_tags.clone_from(&before.absent_tags);
    }
}
