//! Ciò che una modifica cambia nella configurazione del repository, per poter tornare indietro.

use std::collections::BTreeMap;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::{ChangingGit, Git};

const COMMAND: &str = "config";

/// Impostazioni scritte nel repository, con tutti i loro valori. Possono contenere password.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct LocalSettings(BTreeMap<String, Vec<String>>);

impl std::fmt::Debug for LocalSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_set().entries(self.0.keys()).finish()
    }
}

pub async fn read_local_settings(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<LocalSettings, GitError> {
    let reading = git.reading(repository, COMMAND, ["--local", "--list", "-z"]);
    let output = reading.output().await?;
    Ok(LocalSettings::parse(&String::from_utf8_lossy(&output)))
}

impl LocalSettings {
    /// Per ogni impostazione il nome, un a capo e il valore. Senza un valore vuol dire "sì", e non si può riscrivere uguale:
    /// vale lo stesso.
    fn parse(output: &str) -> Self {
        let mut settings = BTreeMap::<String, Vec<String>>::new();
        for entry in output.split_terminator('\0') {
            let (key, value) = entry.split_once('\n').unwrap_or((entry, "true"));
            let values = settings.entry(key.to_owned()).or_default();
            values.push(value.to_owned());
        }
        Self(settings)
    }

    fn values(&self, key: &str) -> &[String] {
        self.0.get(key).map_or(&[], Vec::as_slice)
    }

    /// Primo valore, che per un indirizzo è quello che conta.
    pub fn first(&self, key: &str) -> Option<&str> {
        self.values(key).first().map(String::as_str)
    }
}

/// Impostazioni diverse fra prima e dopo una modifica, con i valori di allora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsChange {
    before: LocalSettings,
    after: LocalSettings,
}

impl SettingsChange {
    pub fn between(before: LocalSettings, after: LocalSettings) -> Self {
        let (mut before, mut after) = (before.0, after.0);
        let same: Vec<_> = before
            .iter()
            .filter(|(key, values)| after.get(*key) == Some(values))
            .map(|(key, _)| key.clone())
            .collect();
        for key in same {
            before.remove(&key);
            after.remove(&key);
        }
        Self {
            before: LocalSettings(before),
            after: LocalSettings(after),
        }
    }

    fn keys(&self) -> impl Iterator<Item = &String> {
        let added = self.after.0.keys();
        let added = added.filter(|key| !self.before.0.contains_key(*key));
        self.before.0.keys().chain(added)
    }

    /// Vero se le impostazioni sono ancora come le ha lasciate la modifica.
    pub fn is_as_left(&self, now: &LocalSettings) -> bool {
        self.keys()
            .all(|key| now.values(key) == self.after.values(key))
    }

    /// Vero se sono già tornate com'erano.
    pub fn is_taken_back(&self, now: &LocalSettings) -> bool {
        self.keys()
            .all(|key| now.values(key) == self.before.values(key))
    }

    /// Rimette i valori di prima. Uno alla volta: git prenota il file della configurazione.
    pub async fn take_back(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        let now = read_local_settings(git.reader(), repository).await?;
        for key in self.keys() {
            let before = self.before.values(key);
            if now.values(key) == before {
                continue;
            }
            if !now.values(key).is_empty() {
                let arguments = ["--local", "--unset-all", key];
                git.change(repository, COMMAND, arguments).run().await?;
            }
            for value in before {
                let arguments = ["--local", "--add", key, value];
                git.change(repository, COMMAND, arguments).run().await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{LocalSettings, SettingsChange};

    #[test]
    fn only_what_changed_is_remembered() {
        let before = "a.same\n1\0a.twice\n1\0a.twice\n2\0a.gone\nx\0a.moved\nx\0";
        let after = "a.same\n1\0a.twice\n1\0a.new\ny\0a.moved\ny\0";
        let [before, after] = [before, after].map(LocalSettings::parse);
        let change = SettingsChange::between(before.clone(), after.clone());
        let keys: Vec<_> = change.keys().collect();
        assert_eq!(keys, ["a.gone", "a.moved", "a.twice", "a.new"]);
        assert!(change.is_as_left(&after) && !change.is_as_left(&before));
        assert!(change.is_taken_back(&before) && !change.is_taken_back(&after));
        // Le altre impostazioni possono cambiare.
        let later = LocalSettings::parse("a.same\n2\0a.twice\n1\0a.new\ny\0a.moved\ny\0");
        assert!(change.is_as_left(&later));
    }

    #[test]
    fn a_setting_without_a_value_means_yes() {
        let settings = LocalSettings::parse("a.flag\0b.url\nfirst\0b.url\nsecond\0");
        assert_eq!(settings.first("a.flag"), Some("true"));
        assert_eq!(settings.first("b.url"), Some("first"));
        assert_eq!(settings.first("c"), None);
    }
}
