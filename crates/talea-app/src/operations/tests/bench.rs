//! Banco di prova per le operazioni che modificano un repository.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::SearchEnvironment;
use talea_testkit::TestRepository;

use crate::{App, AppParts, EditorEnvironment, FolderAccess, Settings, TrashCan};

/// Repository aperto, con il git che lo modifica isolato dal PC e una cartella al posto del cestino.
pub struct Bench {
    app: App,
    id: Value,
    pub test: TestRepository,
}

/// `topic` cambia la prima riga di `shared.txt` e aggiunge `topic.txt`. Si comincia da `main`.
pub fn with_topic() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test
}

/// Come [`with_topic`], ma anche `main` è andato avanti, senza toccare gli stessi file.
pub fn with_two_stories() -> TestRepository {
    let test = with_topic();
    test.write("main.txt", "main\n");
    test.commit("Main");
    test
}

/// Come [`with_topic`], ma anche `main` ha cambiato la prima riga di `shared.txt`.
pub fn with_conflict() -> TestRepository {
    let test = with_topic();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main");
    test
}

/// Richiesta di unire `topic`.
pub fn merge_topic(local_changes: &str) -> Value {
    json!({ "branch": { "kind": "local", "name": "topic" }, "localChanges": local_changes })
}

/// Scelta di una versione per `shared.txt`.
pub fn side(side: &str) -> Value {
    json!({ "path": "shared.txt", "side": side })
}

/// Risposta di un'operazione riuscita.
pub fn done(is_work_stashed: bool) -> Value {
    json!({ "kind": "done", "isWorkStashed": is_work_stashed })
}

impl Bench {
    pub async fn new(test: TestRepository) -> Self {
        let trash = test.parent().join("trash");
        std::fs::create_dir_all(&trash).unwrap();
        let programs = test.parent().join("programs");
        let parts = AppParts::of_this_computer(FolderAccess::Everywhere, Settings::forgetful());
        let app = App::new(AppParts {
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
        });
        let input = json!({ "path": test.work_tree() });
        let id = app.call("repo.open", input).await.unwrap()["id"].clone();
        Self { app, id, test }
    }

    pub async fn try_call(&self, operation: &str, mut input: Value) -> Result<Value, ErrorCode> {
        input["repository"] = self.id.clone();
        let answer = self.app.call(operation, input).await;
        answer.map_err(|error| {
            // Compare solo se la prova fallisce.
            println!("{operation}: {error:?}");
            error.code
        })
    }

    /// Operazione che non riguarda un repository.
    pub async fn call_general(&self, operation: &str, input: Value) -> Result<Value, ErrorCode> {
        let answer = self.app.call(operation, input).await;
        answer.map_err(|error| error.code)
    }

    pub async fn call(&self, operation: &str, input: Value) -> Value {
        let answer = self.try_call(operation, input).await;
        answer.unwrap_or_else(|code| panic!("{operation} failed: {code:?}"))
    }

    /// Hook installato dall'utente per tutti i suoi repository: non serve chiedere se si fida.
    pub fn user_hook(&self, name: &str, script: &str) {
        let folder = self.test.parent().join("hooks");
        std::fs::create_dir_all(&folder).unwrap();
        let hook = folder.join(name);
        std::fs::write(&hook, format!("#!/bin/sh\n{script}\n")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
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
            "talea-waiting-stash",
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

    pub async fn status(&self) -> Value {
        self.call("repo.status", json!({})).await
    }

    /// Come se Talea fosse stata chiusa e riaperta.
    pub async fn restarted(self) -> Self {
        Self::new(self.test).await
    }

    pub async fn next_undo(&self) -> Value {
        self.call("undo.next", json!({})).await["kind"].clone()
    }
}
