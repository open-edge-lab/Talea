//! I riferimenti di un repository com'erano in un certo momento.

use std::collections::BTreeMap;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::Git;
use crate::work_file::folded;

pub(crate) const BRANCHES: &str = "refs/heads/";
pub(crate) const REMOTES: &str = "refs/remotes/";
pub(crate) const TAGS: &str = "refs/tags/";

/// I nomi sono quelli completi, come `refs/remotes/origin/main`, scritti come li elenca git.
#[derive(Debug, Clone, Default)]
pub struct KnownReferences {
    objects: BTreeMap<String, ObjectId>,
    /// Quelli che sono solo un altro nome, come `refs/remotes/origin/HEAD`, che porta al branch principale.
    others: BTreeMap<String, String>,
}

impl KnownReferences {
    pub(crate) const FORMAT: &str = "--format=%(refname) %(symref) %(objectname)";

    /// Solo quelli che stanno in questi posti.
    pub(crate) async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        places: &[&str],
    ) -> Result<Self, GitError> {
        let places = places.iter().map(|place| place.trim_end_matches('/'));
        let arguments = [Self::FORMAT].into_iter().chain(places);
        let reading = git.reading(repository, "for-each-ref", arguments);
        let listed = reading.output().await?;
        Ok(Self::parse(&String::from_utf8_lossy(&listed)))
    }

    /// Uno per riga.
    pub(crate) fn parse(listed: &str) -> Self {
        let mut known = Self::default();
        for (names, object) in listed.lines().filter_map(|line| line.rsplit_once(' ')) {
            match (names.split_once(' '), ObjectId::parse(object)) {
                (Some((name, "")), Some(object)) => {
                    known.objects.insert(name.to_owned(), object);
                }
                (Some((name, other)), _) => {
                    known.others.insert(name.to_owned(), other.to_owned());
                }
                _ => {}
            }
        }
        known
    }

    pub(crate) fn get(&self, name: &str) -> Option<ObjectId> {
        self.objects.get(name).copied()
    }

    /// Nomi dei branch locali.
    pub(crate) fn branches(&self) -> impl Iterator<Item = &str> {
        self.inside(BRANCHES.to_owned()).map(|(name, _)| name)
    }

    /// I branch di un remoto, senza il suo nome.
    pub(crate) fn branches_of(&self, remote: &str) -> impl Iterator<Item = (&str, ObjectId)> {
        self.inside(format!("{REMOTES}{remote}/"))
    }

    /// I branch di un remoto, sotto al posto che occupano sul disco.
    pub(crate) fn places_of(&self, remote: &str) -> BTreeMap<String, ObjectId> {
        let branches = self.branches_of(remote);
        branches
            .map(|(name, object)| (folded(name), object))
            .collect()
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = (&str, ObjectId)> {
        let all = self.objects.iter();
        all.map(|(name, object)| (name.as_str(), *object))
    }

    pub(crate) fn tags(&self) -> impl Iterator<Item = (&str, ObjectId)> {
        self.inside(TAGS.to_owned())
    }

    /// Il branch principale di un remoto, se qualcuno lo ha scritto qui.
    pub(crate) fn main_of(&self, remote: &str) -> Option<&str> {
        let main = self.others.get(&format!("{REMOTES}{remote}/HEAD"))?;
        let own = main.strip_prefix(REMOTES)?.strip_prefix(remote)?;
        own.strip_prefix('/')
    }

    /// Quelli di tutti i remoti, con il nome completo.
    pub(crate) fn mains(&self) -> impl Iterator<Item = &str> {
        let heads = self.others.iter();
        let heads = heads.filter(|(name, _)| name.starts_with(REMOTES) && name.ends_with("/HEAD"));
        heads.map(|(_, main)| main.as_str())
    }

    fn inside(&self, folder: String) -> impl Iterator<Item = (&str, ObjectId)> {
        let from = self.objects.range(folder.clone()..);
        from.map_while(move |(name, object)| {
            let name = name.strip_prefix(folder.as_str())?;
            Some((name, *object))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::KnownReferences;

    #[test]
    fn branches_are_told_apart_by_remote() {
        let commit = "a".repeat(40);
        let names = [
            "refs/heads/main ",
            "refs/remotes/origin/HEAD refs/remotes/origin/main",
            "refs/remotes/origin/main ",
            "refs/remotes/origin/topic/a ",
            "refs/remotes/original/main ",
            "refs/tags/v1 ",
        ];
        let lines = names.map(|name| format!("{name} {commit}\n"));
        let known = KnownReferences::parse(&lines.concat());
        let names = |remote| known.branches_of(remote).map(|(name, _)| name).collect();
        let own: Vec<_> = names("origin");
        assert_eq!(own, ["main", "topic/a"]);
        assert_eq!(known.main_of("origin"), Some("main"));
        assert_eq!(known.main_of("original"), None);
        assert!(known.mains().eq(["refs/remotes/origin/main"]));
        assert_eq!(
            known.tags().map(|(name, _)| name).collect::<Vec<_>>(),
            ["v1"]
        );
        assert!(known.get("refs/heads/main").is_some());
    }
}
