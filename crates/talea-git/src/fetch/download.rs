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
use super::tags::choose_tags;
use crate::clone::{RemoteHead, read_remote_head};
use crate::error::GitError;
use crate::network_failure::network_failure;
use crate::object_id::ObjectId;
use crate::remote_names::{Evidence, Learned, Owner, Room};
use crate::runner::{Answer, ChangingGit, Network};
use crate::work_file::{IS_CASE_IGNORED, folded};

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
    /// Il branch principale del remoto, se si sa.
    main: Option<String>,
    /// Commit appena arrivati: quelli dei branch e, se un tag li aspettava, anche gli altri.
    pub arrived: BTreeSet<ObjectId>,
}

impl Look {
    /// Ogni branch da ricordare qui, e dove porta.
    pub fn targets(&self) -> impl Iterator<Item = (&str, CommitId)> {
        let owners = self.learned.names();
        owners.filter_map(|name| Some((name, self.listed.commit_of(name)?)))
    }

    /// Vero per il branch principale e per quelli che si seguono.
    fn is_important(&self, name: &str, rules: &FetchRules) -> bool {
        self.main.as_deref() == Some(name) || rules.followed.contains(name)
    }

    /// I posti degli altri: chi può scrivere nel remoto li sposta quando vuole.
    pub fn moving(&self, rules: &FetchRules) -> BTreeSet<String> {
        let (important, others): (Vec<_>, Vec<_>) = self
            .listed
            .names()
            .partition(|name| self.is_important(name, rules));
        let mut moving: BTreeSet<_> = others.into_iter().map(folded).collect();
        for name in important {
            moving.remove(&folded(name));
        }
        moving
    }

    /// Quando scriverlo: per primi quelli importanti, per ultimi quelli che l'altra volta non si erano potuti scrivere.
    pub fn turn_of(&self, name: &str, rules: &FetchRules) -> usize {
        if self.is_important(name, rules) {
            return 0;
        }
        let before = self.before.as_ref();
        1 + usize::from(before.is_some_and(|before| before.has_failed(name)))
    }

    /// Chi si trova in un posto, se è ancora dove lo ha visto Talea.
    pub fn known_at(&self, name: &str, object: ObjectId) -> Option<Owner> {
        let owner = self.before.as_ref()?.owner_at(name)?;
        let is_there = owner.commit.map(ObjectId::of_commit) == Some(object);
        (owner.is_sure && is_there).then(|| owner.clone())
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
        if self.bring_new(&rules, &mut look).await?.is_some() {
            // Fra l'elenco e lo scaricamento qualcuno ha riscritto un branch: si chiede di nuovo.
            look = self.look(&rules, wanted.main).await?;
            if let Some(answer) = self.bring_new(&rules, &mut look).await? {
                return Err(network_failure(answer, COMMAND));
            }
        }
        self.write_branches(&rules, &mut look).await?;
        self.bring_tags(&rules, &mut look).await?;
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
        let known = network.names().of(repository, remote).unwrap_or_default();
        let here = network.known();
        let before = IS_CASE_IGNORED.then_some(&known);
        let mut evidence = Evidence {
            listed: listed.names().collect(),
            unreadable: listed
                .unreadable
                .branches
                .iter()
                .map(String::as_str)
                .collect(),
            main: main.map(ReferenceName::as_str).or(here.main_of(remote)),
            is_main_told: main.is_some(),
            followed: rules.followed.iter().map(String::as_str).collect(),
            here: here.branches_of(remote).map(|(name, _)| name).collect(),
            before,
            room: Room::for_branches(repository, remote, rules.has_long_paths),
        };
        let mut decision = evidence.decide();
        let asked;
        if decision.has_doubts && main.is_none() {
            // Quello che si ricorda qui può mancare, o essere cambiato.
            asked = read_remote_head(git, repository, remote, network).await?;
            evidence.main = match &asked {
                RemoteHead::Branch { name, .. } => Some(name.as_str()),
                RemoteHead::Commit(_) | RemoteHead::Nowhere => None,
            };
            evidence.is_main_told = true;
            decision = evidence.decide();
        }
        let main = evidence.main.map(str::to_owned);
        let mut learned = decision.learned;
        learned.locate(
            &known,
            |name| listed.commit_of(name),
            |name| rules.followed.contains(name),
        );
        learned.keep_tags_of(&known);
        learned.note_list();
        for (name, why) in learned.left_out() {
            tracing::warn!(remote, name, ?why, "a branch of the remote is left out");
        }
        Ok(Look {
            listed,
            learned,
            before: IS_CASE_IGNORED.then_some(known),
            main,
            arrived: BTreeSet::new(),
        })
    }

    /// Scarica i commit dei branch che si sono mossi, e la prima volta tutti i tag. Se l'elenco non vale più
    /// restituisce ciò che ha detto git.
    async fn bring_new(
        &self,
        rules: &FetchRules,
        look: &mut Look,
    ) -> Result<Option<Answer>, GitError> {
        let known = self.network.known();
        let here = known.places_of(self.remote);
        let targets = look
            .targets()
            .map(|(name, commit)| (name, ObjectId::of_commit(commit)));
        let moved = targets.filter(|(name, object)| here.get(&folded(name)) != Some(object));
        let commits: BTreeSet<_> = moved.map(|(_, object)| object).collect();
        let mut objects = commits.clone();
        if rules.tags == WantedTags::All {
            let room = Room::for_tags(self.repository, rules.has_long_paths);
            let tags = choose_tags(&look.listed, known.tags().map(|(name, _)| name), room);
            objects.extend(tags.new.values().map(|tag| tag.object));
        }
        let outdated = self.bring(&objects).await?;
        if outdated.is_none() {
            self.note_arrived(look, &commits).await?;
        }
        Ok(outdated)
    }

    /// Scarica proprio questi oggetti, con tutto ciò che serve a leggerli. Nessun riferimento cambia. Se ci sono già
    /// git non si collega nemmeno.
    pub(super) async fn bring(
        &self,
        objects: &BTreeSet<ObjectId>,
    ) -> Result<Option<Answer>, GitError> {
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
