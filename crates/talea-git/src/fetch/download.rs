//! Scaricare da un remoto, anche quando git non riesce ad aggiornare tutti i suoi branch al primo tentativo.

use std::collections::BTreeSet;

use talea_core::{AnyBranch, ReferenceName, RemoteBranch, RepositoryLayout};

use super::COMMAND;
use crate::error::GitError;
use crate::network_failure::network_failure;
use crate::push::forget_remote_branch;
use crate::references::read_references;
use crate::runner::{Answer, ChangingGit, Network};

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
    /// Il branch principale del remoto, se qui non se ne conosce ancora nessuno.
    pub main: Option<&'a ReferenceName>,
    /// Un riferimento da ricordare anche altrove: il suo nome completo nel remoto, e il posto.
    pub also: Option<(&'a str, &'a str)>,
}

impl Download<'_> {
    pub async fn run(&self, wanted: Wanted<'_>) -> Result<Answer, GitError> {
        let needed = wanted.also.map(|(name, _)| name);
        let answer = self.try_once(wanted, needed).await?;
        let written = answer.names_written();
        // Così finisce se ha ricevuto i commit ma non ha potuto aggiornare tutti i branch. Il perché non sempre lo
        // scrive.
        let is_refused = answer.exit_code == Some(1);
        let (namesakes, known) = (self.network.namesakes(), self.network.known());
        if !is_refused
            && !answer.has_lost_lines()
            && !namesakes.are_confused(self.remote, known, &written)
        {
            namesakes.learn(self.remote, &written);
            return Ok(answer);
        }
        let listed = self.list_branches().await?;
        let names = names_in(&listed);
        let has_forgotten = is_refused && self.forget_replaced(&names).await?;
        let sorting = namesakes.sort_out(self, wanted.main, &names, &written);
        if sorting.await? || has_forgotten {
            return self.try_once(wanted, None).await;
        }
        Ok(answer)
    }

    /// Se non si sa ancora quali branch ha il remoto lo chiede, prima che uno possa prendere il posto di un altro.
    pub async fn look_first(&self, main: Option<&ReferenceName>) -> Result<(), GitError> {
        let namesakes = self.network.namesakes();
        if namesakes.are_known(self.remote) {
            return Ok(());
        }
        let listed = self.list_branches().await?;
        let names = names_in(&listed);
        let sorting = namesakes.sort_out(self, main, &names, &[]);
        sorting.await.map(drop)
    }

    /// Lascia fuori i branch che il disco confonderebbe con altri, tranne quello che serve adesso.
    async fn try_once(&self, wanted: Wanted<'_>, needed: Option<&str>) -> Result<Answer, GitError> {
        let fixed = [
            "--progress",
            // Chi lavora anche dal terminale può averci lasciato qualcosa da unire.
            "--no-write-fetch-head",
        ];
        let tags = wanted.all_tags.then_some("--tags");
        let named = ["--end-of-options", self.remote];
        let arguments = fixed.into_iter().chain(tags).chain(named);
        let mut change = self.git.change(self.repository, COMMAND, arguments);
        let key = format!("remote.{}.fetch", self.remote);
        let also = wanted.also.map(|(name, place)| format!("+{name}:{place}"));
        let rules = self.network.namesakes().rules(self.remote, needed);
        for rule in rules.into_iter().chain(also) {
            change = change.with_setting(&key, rule);
        }
        change.over(self.network).answer().await
    }

    /// Righe come `<commit><TAB>refs/heads/main`.
    async fn list_branches(&self) -> Result<String, GitError> {
        const COMMAND: &str = "ls-remote";
        let arguments = ["--heads", "--end-of-options", self.remote];
        let listing = self.git.change(self.repository, COMMAND, arguments);
        let answer = listing.over(self.network).keeping_output().answer().await?;
        if answer.exit_code != Some(0) {
            return Err(network_failure(answer, COMMAND));
        }
        Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
    }

    /// Dimentica i branch di un remoto al cui posto ce n'è un altro: se `a` non c'è più ed è nato `a/b`, finché si
    /// ricorda il primo non c'è posto per il secondo. Gli altri restano, anche se nel remoto non ci sono più: possono
    /// essere l'ultima traccia di qualche commit. Vero se ce n'erano.
    async fn forget_replaced(&self, names: &BTreeSet<&str>) -> Result<bool, GitError> {
        let Some(remote) = ReferenceName::parse(self.remote) else {
            return Ok(false);
        };
        let is_replaced = |name: &str| {
            let folder = format!("{name}/");
            let mut inside = names.range(folder.as_str()..);
            let mut above = name.match_indices('/').map(|(end, _)| &name[..end]);
            !names.contains(name)
                && (inside.next().is_some_and(|it| it.starts_with(&folder))
                    || above.any(|folder| names.contains(folder)))
        };
        let known = read_references(self.git.reader(), self.repository).await?;
        let known = known.remote_branches.into_iter();
        let known =
            known.filter(|known| known.remote == remote.as_str() && is_replaced(&known.name));
        let mut has_forgotten = false;
        for RemoteBranch { name, commit, .. } in known {
            let Some(name) = ReferenceName::parse(name) else {
                continue;
            };
            let remote = remote.clone();
            let branch = AnyBranch::Remote { remote, name };
            forget_remote_branch(self.git, self.repository, &branch, commit).await?;
            has_forgotten = true;
        }
        Ok(has_forgotten)
    }
}

/// I nomi li sceglie il server, e possono essere tantissimi: si cercano, senza confrontarli tutti.
fn names_in(listed: &str) -> BTreeSet<&str> {
    let names = listed.lines().filter_map(|line| line.split_once('\t'));
    let names = names.filter_map(|(_, name)| name.strip_prefix("refs/heads/"));
    names.collect()
}
