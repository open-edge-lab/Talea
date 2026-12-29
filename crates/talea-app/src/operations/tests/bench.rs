//! Banco di prova per le operazioni che modificano un repository.

mod samples;

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::SearchEnvironment;
use talea_git::faults::Faults;
use talea_testkit::{TestRepository, write_script};

pub use self::samples::{
    abandoned, abandoned_with_choices, blocked, conflicts, done, merge_topic, rebase_topic, side,
    with_conflict, with_topic, with_two_stories,
};
use crate::{
    App, AppParts, Browser, EditorEnvironment, FolderAccess, HostingServices, Settings, TrashCan,
    Vault,
};

/// Repository aperto, con il git che lo modifica isolato dal PC e una cartella al posto del cestino.
pub struct Bench {
    app: App,
    id: Value,
    pub test: TestRepository,
    /// Restano anche chiudendo Talea.
    settings: Settings,
}

impl Bench {
    pub async fn new(test: TestRepository) -> Self {
        Self::with_settings(test, Settings::forgetful()).await
    }

    /// L'utente ha già visto ciò che il repository può avviare, come gli hook di un remoto che è una cartella.
    pub async fn trusting(test: TestRepository) -> Self {
        let bench = Self::new(test).await;
        bench.trust().await;
        bench
    }

    async fn with_settings(test: TestRepository, settings: Settings) -> Self {
        let (app, id) = Self::open(&test, &settings).await;
        Self {
            app,
            id,
            test,
            settings,
        }
    }

    /// Con dei servizi finti, un portachiavi vuoto e un elenco al posto del browser.
    pub async fn with_services(
        test: TestRepository,
        services: HostingServices,
        opened: Arc<Mutex<Vec<String>>>,
    ) -> Self {
        let settings = Settings::forgetful();
        let parts = AppParts {
            services,
            vault: Vault::forgetful(),
            browser: Browser::Memory(opened),
            pictures: Some(test.parent().join("pictures")),
            ..Self::parts(&test, &settings)
        };
        let (app, id) = Self::open_with(&test, parts).await;
        Self {
            app,
            id,
            test,
            settings,
        }
    }

    async fn open(test: &TestRepository, settings: &Settings) -> (App, Value) {
        Self::open_with(test, Self::parts(test, settings)).await
    }

    fn parts(test: &TestRepository, settings: &Settings) -> AppParts {
        let trash = test.parent().join("trash");
        std::fs::create_dir_all(&trash).unwrap();
        let programs = test.parent().join("programs");
        let parts = AppParts::of_this_computer(FolderAccess::Everywhere, settings.clone());
        AppParts {
            search: SearchEnvironment {
                variables: test.variables(),
                ..parts.search
            },
            trash: TrashCan::Folder(trash),
            // Nessuno di quelli del PC: una prova non deve aprire finestre.
            editors: EditorEnvironment {
                path: programs.clone().into(),
                program_folders: vec![programs],
                ..EditorEnvironment::default()
            },
            ..parts
        }
    }

    async fn open_with(test: &TestRepository, parts: AppParts) -> (App, Value) {
        let app = App::new(parts);
        let input = json!({ "path": test.work_tree() });
        let id = app.call("repo.open", input).await.unwrap()["id"].clone();
        (app, id)
    }

    pub async fn try_call(&self, operation: &str, mut input: Value) -> Result<Value, ErrorCode> {
        input["repository"] = self.id.clone();
        if operation.starts_with("paused.") && input["paused"].is_null() {
            input["paused"] = self.paused().await;
        }
        if operation == "undo.last" && input["step"].is_null() {
            input["step"] = json!(self.next_step().await);
        }
        let answer = self.app.call(operation, input).await;
        answer.map_err(|error| {
            // Compare solo se la prova fallisce.
            println!("{operation}: {error:?}");
            error.code
        })
    }

    /// Operazione in pausa, come la vede chi chiede di continuarla. Se non ce n'è, una qualsiasi.
    async fn paused(&self) -> Value {
        let status = self.already_read("repo.status").await;
        match &status["paused"] {
            Value::Null => json!({ "kind": "apply_patches", "step": 1, "total": 1 }),
            paused => paused.clone(),
        }
    }

    /// Passo che l'utente vede accanto ad "Annulla". Se non ce n'è, uno qualsiasi.
    async fn next_step(&self) -> u64 {
        let next = self.already_read("undo.next").await;
        next["step"].as_u64().unwrap_or(0)
    }

    /// Ciò che un'interfaccia sa già quando l'utente preme un pulsante. Un guasto voluto non lo riguarda.
    async fn already_read(&self, operation: &str) -> Value {
        let input = json!({ "repository": self.id });
        let reading = self.app.call(operation, input);
        let read = Faults::default().during(reading).await;
        read.unwrap().unwrap()
    }

    /// Operazione che non riguarda un repository.
    pub async fn call_general(&self, operation: &str, input: Value) -> Result<Value, ErrorCode> {
        let answer = self.app.call(operation, input).await;
        answer.map_err(|error| {
            println!("{operation}: {error:?}");
            error.code
        })
    }

    /// Ciò che di un file contiene lo stash più recente, che poi si elimina.
    pub fn taken_from_stash(&self, name: &str) -> String {
        let content = self.test.git(&["show", &format!("stash@{{0}}:{name}")]);
        self.terminal(&["stash", "drop", "--quiet"]);
        content
    }

    pub async fn call(&self, operation: &str, input: Value) -> Value {
        let answer = self.try_call(operation, input).await;
        answer.unwrap_or_else(|code| panic!("{operation} failed: {code:?}"))
    }

    /// Ciò che fanno le interfacce prima di chiudersi.
    pub async fn close(&self) {
        self.app.finish_changes().await;
    }

    /// Hook installato dall'utente per tutti i suoi repository: non serve chiedere se si fida.
    pub fn user_hook(&self, name: &str, script: &str) {
        let folder = self.test.parent().join("hooks");
        write_script(&folder.join(name), script);
        let global = self.test.global_config();
        let (global, folder) = (global.to_str().unwrap(), folder.to_str().unwrap());
        self.test
            .git(&["config", "--file", global, "core.hooksPath", folder]);
    }

    /// Tutto ciò che un ritorno indietro deve rimettere com'era: branch, stage e byte dei file.
    pub fn picture(&self) -> Vec<String> {
        let git = |arguments: &'static [&'static str]| move || self.test.git(arguments);
        let [references, stage, unknown] = std::thread::scope(|scope| {
            let started = [
                scope.spawn(git(&["for-each-ref"])),
                scope.spawn(git(&["ls-files", "-z", "--stage"])),
                scope.spawn(git(&["ls-files", "-z", "--others"])),
            ];
            started.map(|git| git.join().unwrap())
        });
        let folder = self.test.work_tree().join(".git");
        let head = std::fs::read_to_string(folder.join("HEAD")).unwrap();
        let mut picture = vec![references, head];
        // Un'operazione finita non lascia nulla in sospeso.
        let left = [
            "MERGE_HEAD",
            "MERGE_MSG",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-merge",
            "talea-waiting-stashes",
        ];
        let left = left.iter().filter(|name| folder.join(name).exists());
        picture.extend(left.map(|name| format!("in progress: {name}")));
        let entries = stage.split_terminator('\0');
        picture.extend(entries.clone().map(|entry| entry.replace('\t', " ")));
        let known = entries.filter_map(|entry| Some(entry.split_once('\t')?.1));
        for name in known.chain(unknown.split_terminator('\0')) {
            let content = self.test.read(name);
            let content = content.map(|bytes| bytes.escape_ascii().to_string());
            picture.push(format!("{name}: {content:?}"));
        }
        picture
    }

    /// Va avanti con un'operazione e torna indietro: tutto deve essere identico a prima.
    pub async fn there_and_back(&self, operation: &str, input: Value) -> Value {
        let before = self.picture();
        let outcome = self.call(operation, input).await;
        let after = self.picture();
        assert_ne!(after, before, "{operation} changed nothing");
        self.call("undo.last", json!({})).await;
        assert_eq!(self.picture(), before, "{operation} was not undone");
        outcome
    }

    /// L'operazione viene rifiutata e non lascia tracce.
    pub async fn refused(&self, operation: &str, input: Value) -> ErrorCode {
        let before = self.picture();
        let refused = self.try_call(operation, input).await;
        assert_eq!(self.picture(), before, "{operation} left something behind");
        refused.expect_err(operation)
    }

    /// Modifiche rimaste indietro, come le si indica a chi le riprende.
    pub async fn left_behind(&self) -> Value {
        let waiting = self.call("waiting.read", json!({})).await;
        match &waiting["leftBehind"] {
            Value::Null => Value::Null,
            stash => json!({ "stash": stash }),
        }
    }

    pub async fn status(&self) -> Value {
        self.call("repo.status", json!({})).await
    }

    /// Come se Talea fosse stata chiusa e riaperta.
    pub async fn restarted(mut self) -> Self {
        self.restart().await;
        self
    }

    pub async fn restart(&mut self) {
        (self.app, self.id) = Self::open(&self.test, &self.settings).await;
    }

    /// Comando dato dal terminale, che può anche non riuscire.
    pub fn terminal(&self, arguments: &[&str]) {
        let output = std::process::Command::new("git")
            .args(arguments)
            .current_dir(self.test.work_tree())
            .envs(self.test.variables())
            .env("GIT_EDITOR", ":")
            .output()
            .unwrap();
        println!(
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// Contenuto di un file di lavoro, o niente se manca.
    pub fn text(&self, name: &str) -> Option<String> {
        let content = self.test.read(name)?;
        Some(String::from_utf8_lossy(&content).into_owned())
    }

    /// Nomi dei file finiti nel cestino, separati da una virgola.
    pub fn trashed(&self) -> String {
        let files = std::fs::read_dir(self.test.parent().join("trash")).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        names.collect::<Vec<_>>().join(", ")
    }

    pub fn stashes(&self) -> usize {
        self.test.git(&["stash", "list"]).lines().count()
    }

    /// Titoli dei commit, dall'ultimo.
    pub fn subjects(&self) -> String {
        self.test.git(&["log", "--format=%s"]).replace('\n', ", ")
    }

    /// Un altro programma tiene aperto un file: lo lascia leggere e scrivere, ma non eliminare o
    /// sostituire. Fanno così molti editor.
    #[cfg(windows)]
    pub fn hold(&self, name: &str) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARE_READ_AND_WRITE: u32 = 3;
        let mut options = std::fs::File::options();
        let options = options.read(true).share_mode(SHARE_READ_AND_WRITE);
        options.open(self.test.work_tree().join(name)).unwrap()
    }

    /// Quante volte Talea ha avviato un comando, come lo mostra il log.
    pub async fn started(&self, command: &str) -> usize {
        let log = self.call("commands.read", json!({ "after": 0 })).await;
        let commands = log["commands"].as_array().unwrap().iter();
        let same = commands.filter(|known| known["arguments"][0] == command);
        same.count()
    }

    pub async fn next_undo(&self) -> Value {
        self.call("undo.next", json!({})).await["change"]["kind"].clone()
    }
}
