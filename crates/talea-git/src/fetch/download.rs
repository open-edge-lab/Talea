//! Scaricare tutto ciò che c'è di nuovo in un remoto.
//!
//! Git i nomi li scriverebbe da sé, uno dopo l'altro. Dove il disco non distingue le maiuscole un branch prenderebbe
//! così il posto di un altro, e ne basterebbe uno con un nome strano per fermarli tutti. Talea chiede invece al remoto
//! che cosa ha, sceglie, scarica solo i commit, e i nomi li scrive lei alla fine. Se ci si ferma prima non è cambiato
//! nulla.

use std::collections::BTreeSet;

use talea_core::{CommitId, ReferenceName, RepositoryLayout};

use super::COMMAND;
use super::listed::Listed;
use super::rules::{FetchRules, WantedTags};
use super::tags::{ChosenTags, choose_tags};
use crate::clone::{RemoteHead, read_remote_head};
use crate::error::GitError;
use crate::known_commits::read_present;
use crate::known_references::KnownReferences;
use crate::network_failure::network_failure;
use crate::object_id::ObjectId;
use crate::remote_names::{Evidence, Learned};
use crate::runner::{Answer, ChangingGit, Network};
use crate::work_file::folded;

/// Un remoto da cui si scarica.
#[derive(Debug, Clone, Copy)]
pub(super) struct Download<'a> {
    pub git: &'a ChangingGit,
    pub repository: &'a RepositoryLayout,
    pub remote: &'a str,
    pub network: &'a Network,
}

/// Che cosa si vuole, oltre a ciò che dice la configurazione.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Wanted<'a> {
    /// Vero la prima volta: anche i tag che non portano a nessun branch.
    pub all_tags: bool,
    /// Il branch principale del remoto, se lo si è appena chiesto.
    pub main: Option<&'a ReferenceName>,
}

/// Ciò che ha detto il remoto, e che cosa se n'è deciso.
#[derive(Debug)]
pub(super) struct Look {
    pub listed: Listed,
    pub learned: Learned,
    /// Ciò che si sapeva la volta prima.
    pub before: Option<Learned>,
}

impl Look {
    /// Ogni branch da ricordare qui, e dove porta.
    pub fn targets(&self) -> impl Iterator<Item = (&str, CommitId)> {
        let owners = self.learned.names();
        owners.filter_map(|name| Some((name, self.listed.commit_of(name)?)))
    }

    /// Vero se lì si trova un branch che qui si confonde con questo: dal terminale git li scrive nello stesso posto.
    pub fn is_of_a_rival(&self, name: &str, object: ObjectId) -> bool {
        let commit = object.as_commit();
        let mut rivals = self.learned.rivals_of(name);
        rivals.any(|rival| self.listed.commit_of(rival) == Some(commit))
            || self.listed.is_unreadable_at(commit)
    }
}

impl Download<'_> {
    pub async fn run(&self, wanted: Wanted<'_>) -> Result<(), GitError> {
        let mut rules = FetchRules::read(self).await?;
        if wanted.all_tags {
            rules.tags = WantedTags::All;
        }
        let mut look = self.look(&rules, wanted.main).await?;
        if self.bring_new(&rules, &look).await?.is_some() {
            // Fra l'elenco e lo scaricamento qualcuno ha riscritto un branch: si chiede di nuovo.
            look = self.look(&rules, wanted.main).await?;
            if let Some(answer) = self.bring_new(&rules, &look).await? {
                return Err(network_failure(answer, COMMAND));
            }
        }
        let tags = self.bring_tags(&rules, &look).await?;
        self.write_names(&rules, look, tags).await?;
        self.follow_other_rules(&rules).await
    }

    /// Chiede al remoto che cosa ha, e sceglie quali branch ricordare.
    async fn look(
        &self,
        rules: &FetchRules,
        main: Option<&ReferenceName>,
    ) -> Result<Look, GitError> {
        let Self {
            git,
            repository,
            remote,
            network,
        } = *self;
        let mut listed = Listed::read(self, rules.tags != WantedTags::None).await?;
        listed.keep_branches(|name| rules.wants(name));
        let before = network.names().of(repository, remote);
        let here = network.known();
        let mut evidence = Evidence {
            listed: listed.names().collect(),
            unreadable: listed
                .unreadable
                .branches
                .iter()
                .map(String::as_str)
                .collect(),
            main: main.map(ReferenceName::as_str).or(here.main_of(remote)),
            followed: rules.followed.iter().map(String::as_str).collect(),
            here: here.branches_of(remote).map(|(name, _)| name).collect(),
            before: before.as_ref(),
        };
        let mut decision = evidence.decide();
        let asked;
        if decision.has_doubts && main.is_none() {
            // Quello che si ricorda qui può mancare, o essere cambiato.
            asked = read_remote_head(git, repository, remote, network).await?;
            if let RemoteHead::Branch { name, .. } = &asked {
                evidence.main = Some(name.as_str());
                decision = evidence.decide();
            }
        }
        let learned = decision.learned;
        for (name, why) in learned.left_out() {
            tracing::warn!(remote, name, ?why, "a branch of the remote is left out");
        }
        Ok(Look {
            listed,
            learned,
            before,
        })
    }

    /// Scarica i commit dei branch che si sono mossi, e la prima volta tutti i tag. Se l'elenco non vale più
    /// restituisce ciò che ha detto git.
    async fn bring_new(&self, rules: &FetchRules, look: &Look) -> Result<Option<Answer>, GitError> {
        let known = self.network.known();
        let here = known.places_of(self.remote);
        let targets = look
            .targets()
            .map(|(name, commit)| (name, ObjectId::of_commit(commit)));
        let moved = targets.filter(|(name, object)| here.get(&folded(name)) != Some(object));
        let mut objects: BTreeSet<_> = moved.map(|(_, object)| object).collect();
        if rules.tags == WantedTags::All {
            let tags = choose_tags(&look.listed, known.tags().map(|(name, _)| name));
            objects.extend(tags.new.values().map(|tag| tag.object));
        }
        self.bring(&objects).await
    }

    /// I tag nuovi: di solito solo quelli dei commit che ormai ci sono.
    async fn bring_tags(&self, rules: &FetchRules, look: &Look) -> Result<ChosenTags, GitError> {
        let (git, repository) = (self.git.reader(), self.repository);
        // Mentre si scaricava l'utente può averne creati altri.
        let here = KnownReferences::read(git, repository, &["refs/tags"]).await?;
        let mut tags = choose_tags(&look.listed, here.tags().map(|(name, _)| name));
        if rules.tags == WantedTags::Usual && !tags.new.is_empty() {
            let targets: BTreeSet<_> = tags.new.values().map(|tag| tag.target).collect();
            let present = read_present(git, repository, &targets).await?;
            tags.new.retain(|_, tag| present.contains(&tag.target));
            let objects = tags.new.values().map(|tag| tag.object).collect();
            if let Some(answer) = self.bring(&objects).await? {
                return Err(network_failure(answer, COMMAND));
            }
        }
        Ok(tags)
    }

    /// Scarica proprio questi oggetti, con tutto ciò che serve a leggerli. Nessun riferimento cambia. Se ci sono già
    /// git non si collega nemmeno.
    async fn bring(&self, objects: &BTreeSet<ObjectId>) -> Result<Option<Answer>, GitError> {
        if objects.is_empty() {
            return Ok(None);
        }
        let objects: Vec<_> = objects.iter().map(ToString::to_string).collect();
        let options = ["--no-tags", "--no-prune"];
        let answer = self
            .ask_git(&options, objects.join("\n").into_bytes())
            .await?;
        if answer.exit_code == Some(0) {
            return Ok(None);
        }
        let is_outdated =
            answer.git_says("not our ref") || answer.git_says("request for unadvertised object");
        if is_outdated {
            Ok(Some(answer))
        } else {
            Err(network_failure(answer, COMMAND))
        }
    }

    /// Regole che non sono quelle di sempre: le ha scritte l'utente, e i loro nomi li scrive git.
    async fn follow_other_rules(&self, rules: &FetchRules) -> Result<(), GitError> {
        let Some(rules) = rules.for_git() else {
            return Ok(());
        };
        let answer = self.ask_git(&["--no-tags"], rules).await?;
        if answer.exit_code == Some(0) {
            Ok(())
        } else {
            Err(network_failure(answer, COMMAND))
        }
    }

    /// `wanted` dice che cosa scaricare, una riga per ogni cosa. La configurazione non conta.
    async fn ask_git(&self, options: &[&str], wanted: Vec<u8>) -> Result<Answer, GitError> {
        let fixed = [
            "--progress",
            // Chi lavora anche dal terminale può averci lasciato qualcosa da unire.
            "--no-write-fetch-head",
            "--refmap=",
            "--stdin",
        ];
        let named = ["--end-of-options", self.remote];
        let arguments = fixed.iter().chain(options).chain(&named);
        let change = self.git.change(self.repository, COMMAND, arguments);
        change.about(wanted).over(self.network).answer().await
    }
}
