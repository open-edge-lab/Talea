//! Gli alberi che uno stash registra, preparati in uno stage a parte.

use std::path::Path;

use talea_core::{ChosenFiles, CommitId, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::read_registered;
use crate::runner::ChangingGit;
use crate::stage::one_per_field;
use crate::staged_file::{StagedFiles, read_submodules_in};
use crate::work_file::{WorkFile, is_repository};

pub struct Trees<'a> {
    pub git: &'a ChangingGit,
    pub repository: &'a RepositoryLayout,
}

impl Trees<'_> {
    /// Un commit con sopra ciò che è in stage. Lo stage a parte resta così.
    pub async fn of_stage(
        &self,
        staged: &StagedFiles,
        base: CommitId,
        stage: &Path,
    ) -> Result<String, GitError> {
        self.start_from(base, stage).await?;
        let (arguments, input) = staged.request();
        self.run("update-index", arguments, stage, input).await?;
        self.write_tree(stage).await
    }

    /// Un commit con sopra alcuni file come sono nella cartella. In stage non c'è nulla.
    pub async fn of_work(
        &self,
        files: &[RepositoryPath],
        base: CommitId,
        folder: &Path,
    ) -> Result<String, GitError> {
        if files.is_empty() {
            return Ok(format!("{base}^{{tree}}"));
        }
        if let Some(tree) = self.over_current_stage(files, base, folder).await {
            return Ok(tree);
        }
        let stage = folder.join("tracked");
        self.start_from(base, &stage).await?;
        self.with(files, &stage).await
    }

    /// Come [`Self::of_work`], partendo dallo stage del repository invece che dall'albero del commit: con molti file
    /// costa quattro volte meno. Niente se qualcosa non torna: lo stage può essere cambiato proprio adesso.
    async fn over_current_stage(
        &self,
        files: &[RepositoryPath],
        base: CommitId,
        folder: &Path,
    ) -> Option<String> {
        let current = self.repository.git_dir().join("index");
        let chosen = ChosenFiles::try_from(files.to_vec()).ok()?;
        let names: Vec<_> = chosen.names().collect();
        let commit = base.to_string();
        let registered = read_registered(self.git.reader(), self.repository, &commit, &names);
        let (current, registered) = tokio::join!(tokio::fs::read(current), registered);
        let (current, registered) = (current.ok()?, registered.ok()?);
        // Una copia non si tocca, e intanto dice se lo stage è davvero come il commit.
        let (untouched, stage) = (folder.join("untouched"), folder.join("copied"));
        for copy in [&untouched, &stage] {
            tokio::fs::write(copy, &current).await.ok()?;
        }
        let changed = async {
            // Ciò che lo stage ricorda di questi file, come la data, non deve contare: si rileggono. Toglierli non basta:
            // git guarda la voce di prima per sapere se un file è eseguibile, dove il disco non lo dice, e se
            // conservarne i fine riga.
            let (arguments, input) = StagedFiles::registered(&chosen, &registered).request();
            self.run("update-index", arguments, &stage, input).await?;
            self.with(files, &stage).await
        };
        let (is_same, tree) = tokio::join!(self.is_like(base, &untouched), changed);
        (is_same.unwrap_or(false)).then_some(tree.ok()?)
    }

    /// Vero se uno stage contiene proprio ciò che registra un commit.
    async fn is_like(&self, commit: CommitId, stage: &Path) -> Result<bool, GitError> {
        // Un submodule può chiedere di essere ignorato, e allora qui sembrerebbe uguale.
        let every = "--ignore-submodules=none";
        let arguments = ["--cached", "--quiet", every, &commit.to_string(), "--"];
        let reading = self.git.reader();
        let reading = reading.reading(self.repository, "diff-index", arguments);
        let (exit_code, _) = reading.with_stage(stage).answer().await?;
        Ok(exit_code == Some(0))
    }

    async fn start_from(&self, commit: CommitId, stage: &Path) -> Result<(), GitError> {
        let start = self.run("read-tree", [commit.to_string()], stage, Vec::new());
        start.await.map(drop)
    }

    /// Uno stage a parte con sopra alcuni file come sono nella cartella.
    pub async fn with(&self, files: &[RepositoryPath], stage: &Path) -> Result<String, GitError> {
        self.add(files, stage).await?;
        self.write_tree(stage).await
    }

    async fn forget(
        &self,
        files: impl IntoIterator<Item = &RepositoryPath>,
        stage: &Path,
    ) -> Result<(), GitError> {
        let options = ["--force-remove", "-z", "--stdin"];
        let input = one_per_field(files);
        self.run("update-index", options, stage, input)
            .await
            .map(drop)
    }

    async fn run<I>(
        &self,
        command: &'static str,
        arguments: I,
        stage: &Path,
        input: Vec<u8>,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator,
        I::Item: Into<std::ffi::OsString>,
    {
        let change = self.git.change(self.repository, command, arguments);
        // Gli hook dello stage non saprebbero che non è quello del repository. E chi chiede a git di fidarsi delle voci
        // appena scritte, senza guardare il disco, qui non registrerebbe nulla.
        let change = change.with_stage(stage).without_hooks();
        let change = change.with_setting("core.ignoreStat", "false".to_owned());
        change.about(input).run().await
    }

    /// Mette in uno stage i file come sono adesso, o li toglie se non ci sono più.
    async fn add(&self, files: &[RepositoryPath], stage: &Path) -> Result<(), GitError> {
        let replaced = self.find_replaced(files, stage).await?;
        let files: Vec<_> = files.iter().filter(|it| !replaced.contains(it)).collect();
        if !replaced.is_empty() {
            self.forget(replaced, stage).await?;
        }
        if files.is_empty() {
            return Ok(());
        }
        let options = [
            "--add",
            "--remove",
            // Al posto di un file può esserci una cartella, o il contrario.
            "--replace",
            // Un file che lo sparse checkout tiene fuori dal disco non è stato eliminato.
            "--ignore-skip-worktree-entries",
            "-z",
            "--stdin",
        ];
        let added = self.run("update-index", options, stage, one_per_field(files));
        added.await.map(drop)
    }

    /// File al cui posto c'è una cartella, o che stavano dove ora c'è un file: non ci sono più, ma nominandoli git si
    /// fermerebbe.
    async fn find_replaced<'f>(
        &self,
        files: &'f [RepositoryPath],
        stage: &Path,
    ) -> Result<Vec<&'f RepositoryPath>, GitError> {
        let (git, repository) = (self.git.reader(), self.repository);
        let is_replaced = |path: &&RepositoryPath| match WorkFile::find(repository.root(), path) {
            WorkFile::Folder => !is_repository(repository.root(), path),
            WorkFile::Obstructed => true,
            WorkFile::Missing | WorkFile::File { .. } | WorkFile::Link { .. } => false,
        };
        let mut replaced: Vec<_> = files.iter().filter(is_replaced).collect();
        if replaced.is_empty() {
            return Ok(replaced);
        }
        // La cartella di un submodule che nessuno ha ancora scaricato è vuota.
        let names: Vec<_> = replaced.iter().map(|path| path.as_str()).collect();
        let submodules = read_submodules_in(git, repository, stage, &names).await?;
        replaced.retain(|path| !submodules.contains(path.as_str()));
        Ok(replaced)
    }

    async fn write_tree(&self, stage: &Path) -> Result<String, GitError> {
        let output = self.run("write-tree", [""; 0], stage, Vec::new()).await?;
        parse("write-tree", &output).map(|tree| tree.to_string())
    }
}

pub fn parse(command: &'static str, output: &[u8]) -> Result<ObjectId, GitError> {
    let output = String::from_utf8_lossy(output);
    ObjectId::parse(output.trim_end()).ok_or_else(|| GitError::InvalidOutput {
        command,
        reason: format!("unexpected answer {output:?}"),
    })
}
