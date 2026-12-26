//! Banco di prova per le operazioni che modificano un repository.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::SearchEnvironment;
use talea_testkit::TestRepository;

use crate::{App, AppParts, FolderAccess, Settings, TrashCan};

/// Repository aperto, con il git che lo modifica isolato dal PC e una cartella al posto del cestino.
pub struct Bench {
    app: App,
    id: Value,
    pub test: TestRepository,
}

impl Bench {
    pub async fn new(test: TestRepository) -> Self {
        let trash = test.parent().join("trash");
        std::fs::create_dir(&trash).unwrap();
        let parts = AppParts::of_this_computer(FolderAccess::Everywhere, Settings::forgetful());
        let app = App::new(AppParts {
            search: SearchEnvironment {
                variables: test.variables(),
                ..parts.search
            },
            trash: TrashCan::Folder(trash),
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
        let git = |arguments: &[&str]| self.test.git(arguments);
        let mut picture = vec![
            git(&["for-each-ref"]),
            git(&["ls-files", "--stage"]),
            std::fs::read_to_string(self.test.work_tree().join(".git/HEAD")).unwrap(),
        ];
        let known = git(&["ls-files", "-z"]);
        let unknown = git(&["ls-files", "-z", "--others"]);
        for name in known.split('\0').chain(unknown.split('\0')) {
            if !name.is_empty() {
                picture.push(format!("{name}: {:?}", self.test.read(name)));
            }
        }
        picture
    }

    pub async fn next_undo(&self) -> Value {
        self.call("undo.next", json!({})).await["kind"].clone()
    }
}
