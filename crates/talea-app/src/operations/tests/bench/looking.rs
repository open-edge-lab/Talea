//! Che cosa si vede in un repository dopo un'operazione.

use serde_json::{Value, json};

use super::Bench;

impl Bench {
    /// Ciò che di un file contiene lo stash più recente, che poi si elimina.
    pub fn taken_from_stash(&self, name: &str) -> String {
        let content = self.test.git(&["show", &format!("stash@{{0}}:{name}")]);
        self.terminal(&["stash", "drop", "--quiet"]);
        content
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
            "talea-kept-in-trash",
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
