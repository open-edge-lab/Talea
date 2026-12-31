//! Ritorno alle modifiche locali di prima, partendo da com'è rimasta la cartella dopo un'operazione.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, Clearing, Stamps, clear_files, find_overwritten, is_work_file, known_contents,
    read_hidden, read_status, staged_as_in,
};

use super::ChangeTurn;
use super::local_work::{ChangedFiles, LocalWork, choose, parse_all};

/// Come rimettere delle modifiche locali com'erano.
#[derive(Debug, Clone)]
pub struct WorkReturn {
    before: LocalWork,
    /// Come li ha lasciati l'operazione. Mancano quelli che l'utente ha salvato mentre lavorava.
    after: LocalWork,
    /// File che prima non avevano modifiche, e che l'operazione ha cambiato: rimettendo delle modifiche dove
    /// un file ha preso un altro nome, git le applica a quello nuovo.
    also_changed: Option<(ChosenFiles, LocalWork)>,
    /// Vero se fra ciò che ne è derivato c'è qualcosa che l'utente ha scritto per risolvere dei conflitti.
    holds_choices: bool,
}

impl WorkReturn {
    /// Da preparare a operazione finita, se a scrivere i file è stata Talea. `also_changed` sono quelli cambiati
    /// fuori da `before`.
    pub async fn prepare(
        turn: &ChangeTurn,
        before: LocalWork,
        also_changed: Option<ChosenFiles>,
    ) -> Result<Self, OperationError> {
        let also_changed = match also_changed {
            Some(files) => {
                let after = LocalWork::look(turn, files.clone()).await?;
                Some((files, after))
            }
            None => None,
        };
        Ok(Self {
            after: before.now(turn).await?,
            before,
            also_changed,
            holds_choices: false,
        })
    }

    /// Dimentica come sono i file salvati dopo `seen`, che è da quando li ha scritti l'operazione: ciò che contengono è
    /// dell'utente, e annullando non si sovrascrive.
    #[must_use]
    pub fn without_saved_since(mut self, turn: &ChangeTurn, seen: &Stamps) -> Self {
        let layout = turn.layout();
        self.after
            .remember_only(|path| seen.is_current(layout, path));
        self
    }

    #[must_use]
    pub fn with_choices(self, holds_choices: bool) -> Self {
        Self {
            holds_choices,
            ..self
        }
    }

    /// Com'erano i file prima.
    pub fn earlier(&self) -> &LocalWork {
        &self.before
    }

    pub fn holds_choices(&self) -> bool {
        self.holds_choices
    }

    /// Come [`Self::prepare`], se li ha scritti git: finché lavorano lui e i suoi hook può averlo fatto anche
    /// l'utente.
    pub async fn after_git(
        turn: &ChangeTurn,
        before: LocalWork,
        also_changed: Option<ChosenFiles>,
    ) -> Result<Self, OperationError> {
        let mut back = Self::prepare(turn, before, also_changed).await?;
        let (git, layout) = (turn.git(), turn.layout());
        let files = parse_all(back.files())?.into_iter();
        let present: BTreeSet<_> = files.filter(|path| is_work_file(layout, path)).collect();
        let known = known_contents(git, layout, present.iter().cloned().collect()).await?;
        let is_left = |path: &RepositoryPath| known.contains(path) || !present.contains(path);
        let also = back.also_changed.iter_mut().map(|(_, after)| after);
        for after in also.chain([&mut back.after]) {
            after.remember_only(is_left);
        }
        Ok(back)
    }

    /// File con delle modifiche che vengono da quelle di prima, e che il ritorno sostituisce.
    pub fn derived<'a>(&self, status: &'a WorkTreeStatus) -> BTreeSet<&'a str> {
        let also = self.also_changed.iter().map(|(files, _)| files);
        let known: Vec<_> = also.chain([self.before.files()]).collect();
        let known: BTreeSet<_> = known.iter().flat_map(|files| files.names()).collect();
        let changed = ChangedFiles::of(status).all().into_iter();
        changed.filter(|name| known.contains(name)).collect()
    }

    /// Vero se da allora l'utente non ha cambiato nulla in questi file. Dove li ha riportati all'ultimo commit si può
    /// tornare indietro lo stesso: non c'è nulla da perdere.
    pub async fn is_possible(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        let now = self.before.now(turn).await?;
        let mut changed = now.unlike(&self.before, &self.after);
        if let Some((_, after)) = &self.also_changed {
            changed.extend(after.now(turn).await?.unlike(after, after));
        }
        self.can_rewrite(turn, changed).await
    }

    /// Vero se riscrivere questi file, che nel frattempo sono cambiati, non fa perdere nulla: nemmeno ciò che un altro
    /// commit dice di loro.
    async fn can_rewrite(
        &self,
        turn: &ChangeTurn,
        changed: BTreeSet<RepositoryPath>,
    ) -> Result<bool, OperationError> {
        // Quasi sempre.
        if changed.is_empty() {
            return Ok(true);
        }
        let (git, layout) = (turn.git().reader(), turn.layout());
        let status = read_status(git, layout).await?;
        if !are_free(turn, &status, changed.iter().map(RepositoryPath::as_str)).await? {
            return Ok(false);
        }
        // Sono come nell'ultimo commit. Se però è arrivato dopo e li ha cambiati, rimettendo quelli di allora le sue
        // modifiche sparirebbero senza dirlo.
        let mut changed: Vec<_> = changed.into_iter().collect();
        for head in [&self.before, &self.after]
            .into_iter()
            .filter_map(LocalWork::head)
        {
            let same = staged_as_in(git, layout, &head.to_string(), &changed).await?;
            changed.retain(|path| !same.contains(path));
        }
        Ok(changed.is_empty())
    }

    pub async fn apply(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        // Finché lavoravano git e i suoi hook l'utente può aver scritto proprio qui.
        let now = self.before.now(turn).await?;
        let mut changed = now.unlike(&self.before, &self.after);
        let also = match &self.also_changed {
            Some((files, after)) => {
                let now = after.now(turn).await?;
                changed.extend(now.unlike(after, after));
                Some((files, now))
            }
            None => None,
        };
        if !self.can_rewrite(turn, changed).await? {
            let detail = "a file was saved in the meantime";
            return Err(OperationError::new(ErrorCode::UndoBlocked, detail));
        }
        if let Some((files, now)) = also {
            let (git, layout) = (turn.git(), turn.layout());
            clear_files(git, layout, files, now.stamps(), Clearing::AllOrNone).await?;
        }
        self.before.put_back(turn, now.stamps()).await
    }

    /// File che contengono già le modifiche di prima.
    pub async fn already_back(
        &self,
        turn: &ChangeTurn,
    ) -> Result<Vec<RepositoryPath>, OperationError> {
        self.before.unchanged(turn).await
    }

    /// Tutti i file che riscrive.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let also = self.also_changed.iter().map(|(files, _)| files);
        also.chain([self.before.files()])
            .flat_map(ChosenFiles::names)
    }
}

/// Vero se riscrivere questi file non fa perdere nulla: sono come nell'ultimo commit, o non ci sono. Di quelli
/// ignorati, e di quelli che l'utente ha nascosto a git, lo stato non dice nulla.
pub async fn are_free<'a>(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    files: impl IntoIterator<Item = &'a str>,
) -> Result<bool, OperationError> {
    let layout = turn.layout();
    // Dove un file manca non c'è nulla. Al suo posto può esserci una cartella: chi riscrive si ferma da sé.
    let is_there = |name: &&str| {
        let path = RepositoryPath::parse(*name);
        path.is_some_and(|path| is_work_file(layout, &path))
    };
    let files: BTreeSet<_> = files.into_iter().filter(is_there).collect();
    if !ChangedFiles::of(status).all().is_disjoint(&files) {
        return Ok(false);
    }
    let git = turn.git().reader();
    let hidden = read_hidden(git, layout).await?;
    if hidden.iter().any(|name| files.contains(name.as_str())) {
        return Ok(false);
    }
    let names = files.into_iter().map(str::to_owned).collect();
    let ignored = find_overwritten(git, layout, &[Arrival::Files { names }]).await?;
    Ok(ignored.is_empty())
}

/// File cambiati adesso, che non lo erano in un altro momento e non sono fra quelli indicati.
pub fn changed_since(
    now: &WorkTreeStatus,
    before: &WorkTreeStatus,
    known: Option<&ChosenFiles>,
) -> Result<Option<ChosenFiles>, OperationError> {
    let known: BTreeSet<_> = known.iter().flat_map(|files| files.names()).collect();
    let before = ChangedFiles::of(before).all();
    let now = ChangedFiles::of(now).all().into_iter();
    choose(now.filter(|name| !before.contains(name) && !known.contains(name)))
}
