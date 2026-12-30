//! Branch e tag che il server elenca senza averne i file. Su questo disco due nomi che cambiano solo per le maiuscole
//! non ci starebbero.

use super::GitServer;

impl GitServer {
    /// Crea un branch con un nome che il disco potrebbe confondere con un altro, come `Main` e `main`. Un server vero
    /// li distingue: qui sta in un elenco, invece che in un file con il suo nome.
    pub fn add_packed(&self, repository: &str, branch: &str, commit: &str) {
        let name = format!("refs/heads/{branch}");
        self.set_packed(repository, name.as_bytes(), Some(commit));
    }

    /// Lo stesso per un riferimento qualsiasi, anche con un nome che non è testo. Senza un commit lo toglie.
    pub fn set_packed(&self, repository: &str, name: &[u8], commit: Option<&str>) {
        self.git(repository, &["pack-refs", "--all", "--prune"]);
        let list = self.repository(repository).join("packed-refs");
        let content = std::fs::read(&list).expect("the list of the references");
        let mut lines = content.split(|byte| *byte == b'\n').map(<[u8]>::to_vec);
        lines.next().expect("a header");
        // Senza dire che sotto ai tag c'è il loro commit: git se lo cerca.
        let header = b"# pack-refs with: sorted ".to_vec();
        let name_in = |line: &[u8]| {
            let start = line.iter().position(|byte| *byte == b' ');
            line[start.map_or(0, |start| start + 1)..].to_vec()
        };
        // Sotto a un tag con un messaggio c'è una riga con il suo commit: qui non serve.
        let known = lines.filter(|line| !line.is_empty() && !line.starts_with(b"^"));
        let mut known: Vec<_> = known.filter(|line| name_in(line) != name).collect();
        known.extend(commit.map(|commit| [commit.as_bytes(), b" ", name].concat()));
        known.sort_by_key(|line| name_in(line));
        let mut content = header;
        for line in known {
            content.push(b'\n');
            content.extend(line);
        }
        content.push(b'\n');
        std::fs::write(&list, content).expect("the list of the references");
    }
}
