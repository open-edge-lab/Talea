//! Server Git di prova: risponde come GitHub o GitLab, ma solo a questo computer, e sa anche comportarsi male.

mod asked;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

use self::asked::Asked;
use crate::http::{self, Request};
use crate::isolated_git;

/// Che cosa va storto, da qui in poi.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Mischief {
    #[default]
    None,
    /// Rifiuta tutto con questo codice: 403, 404, 500.
    Refuses(u16),
    /// Riceve la richiesta e non risponde più.
    Hangs,
    /// Risponde all'elenco dei branch, poi la connessione cade dopo questi byte di contenuto.
    FallsAfter(usize),
    /// Invia il contenuto a pezzi di questi byte, con una pausa dopo ognuno.
    IsSlow { bytes: usize, pause: Duration },
    /// Esegue la richiesta, ma la connessione cade prima della risposta.
    FallsBeforeAnswering,
    /// Risponde con una pagina, come fanno le reti degli alberghi.
    SendsAPage,
}

#[derive(Debug, Default)]
struct Manners {
    mischief: Mischief,
    /// Nome e password da indicare, nella forma che ha l'intestazione della richiesta.
    account: Option<String>,
    /// Chiamato fra l'elenco dei branch e il resto: è allora che un collega può arrivare prima.
    meanwhile: Option<Meanwhile>,
    requests: Vec<String>,
}

struct Meanwhile(Box<dyn FnOnce() + Send>);

impl std::fmt::Debug for Meanwhile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Meanwhile")
    }
}

/// Finisce insieme alla prova.
#[derive(Debug)]
pub struct GitServer {
    folder: TempDir,
    address: SocketAddr,
    manners: Arc<Mutex<Manners>>,
}

impl GitServer {
    pub fn start() -> Self {
        let folder = tempfile::tempdir().expect("temporary folder");
        let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
        let address = listener.local_addr().expect("address of the server");
        let manners = Arc::new(Mutex::new(Manners::default()));
        let site = Site {
            root: folder.path().to_owned(),
            manners: Arc::clone(&manners),
        };
        // Il processo della prova finisce senza aspettarlo.
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let site = site.clone();
                thread::spawn(move || site.serve(stream));
            }
        });
        Self {
            folder,
            address,
            manners,
        }
    }

    /// Crea un repository vuoto, e ne restituisce l'indirizzo.
    pub fn create(&self, name: &str) -> String {
        self.create_with(name, "sha1")
    }
    /// Lo stesso, con un certo modo di identificare gli oggetti: `sha1` o `sha256`.
    pub fn create_with(&self, name: &str, format: &str) -> String {
        let format = format!("--object-format={format}");
        let options = ["--quiet", "--bare", "--initial-branch=main", "--template="];
        let mut git = isolated_git(self.folder.path());
        let made = git.arg("init").args(options).args([&format, name]).status();
        assert!(made.is_ok_and(|made| made.success()), "{name} not created");
        self.url(name)
    }

    pub fn url(&self, name: &str) -> String {
        format!("http://{}/{name}", self.address)
    }

    /// Cartella di un repository, per guardarci dentro senza passare dalla rete.
    pub fn repository(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Comando eseguito direttamente nel server.
    pub fn git(&self, name: &str, arguments: &[&str]) -> String {
        let output = isolated_git(&self.repository(name))
            .args(arguments)
            .output();
        let output = output.expect("git must be installed");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "git {arguments:?} failed: {errors}"
        );
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned()
    }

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

    pub fn misbehave(&self, mischief: Mischief) {
        self.manners().mischief = mischief;
    }

    /// Da qui in poi risponde solo a chi si fa riconoscere.
    pub fn require_account(&self, user: &str, password: &str) {
        self.manners().account = Some(http::basic_account(user, password));
    }

    /// Esegue qualcosa una volta sola, dopo aver detto a qualcuno quali branch ci sono.
    pub fn meanwhile(&self, action: impl FnOnce() + Send + 'static) {
        self.manners().meanwhile = Some(Meanwhile(Box::new(action)));
    }

    /// Richieste ricevute, come `GET /team.git/info/refs`.
    pub fn requests(&self) -> Vec<String> {
        self.manners().requests.clone()
    }

    /// Risponde a una richiesta arrivata a un altro server, che ha già riconosciuto chi la fa.
    pub(crate) fn respond(&self, request: &Request, stream: &mut TcpStream) {
        let site = Site {
            root: self.folder.path().to_owned(),
            manners: Arc::clone(&self.manners),
        };
        site.respond(request, stream);
    }

    fn manners(&self) -> MutexGuard<'_, Manners> {
        lock(&self.manners)
    }
}

/// Vero se la richiesta è di `git`.
pub(crate) fn is_for_git(request: &Request) -> bool {
    Asked::by(request).is_some()
}

fn lock(manners: &Mutex<Manners>) -> MutexGuard<'_, Manners> {
    manners.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ciò che serve per rispondere a una richiesta.
#[derive(Debug, Clone)]
struct Site {
    root: PathBuf,
    manners: Arc<Mutex<Manners>>,
}

impl Site {
    /// Una connessione che cade non è un errore della prova: di solito l'ha chiesto lei.
    fn serve(&self, mut stream: TcpStream) {
        if let Some(request) = Request::read(&mut stream) {
            self.respond(&request, &mut stream);
            http::close(stream);
        }
    }

    fn respond(&self, request: &Request, stream: &mut TcpStream) {
        let (mischief, is_known) = {
            let mut manners = lock(&self.manners);
            manners.requests.push(request.line());
            let account = manners.account.as_ref();
            let is_known = account.is_none_or(|account| request.account() == Some(account));
            (manners.mischief.clone(), is_known)
        };
        if !is_known {
            let asks = "WWW-Authenticate: Basic realm=\"Talea test\"\r\n";
            http::answer(stream, 401, asks, b"");
            return;
        }
        let Some(asked) = Asked::by(request) else {
            http::answer(stream, 404, "", b"");
            return;
        };
        match mischief {
            Mischief::Refuses(code) => return http::answer(stream, code, "", b""),
            Mischief::Hangs => return http::wait_until_closed(stream),
            Mischief::SendsAPage => {
                let kind = "Content-Type: text/html\r\n";
                return http::answer(
                    stream,
                    200,
                    kind,
                    b"<html>\nWelcome to the hotel\n</html>\n",
                );
            }
            _ => {}
        }
        let content = self.run(asked, request);
        let meanwhile = lock(&self.manners).meanwhile.take_if(|_| asked.is_list);
        if let Some(Meanwhile(action)) = meanwhile {
            action();
        }
        let kind = asked.content_type();
        match mischief {
            Mischief::FallsBeforeAnswering if !asked.is_list => {}
            Mischief::FallsAfter(bytes) if !asked.is_list => {
                http::start(stream, 200, &kind, content.len());
                // Se chi ascolta se n'è già andato, è caduta lo stesso.
                let _ = stream.write_all(&content[..bytes.min(content.len())]);
            }
            Mischief::IsSlow { bytes, pause } if !asked.is_list => {
                http::start(stream, 200, &kind, content.len());
                for part in content.chunks(bytes) {
                    if stream.write_all(part).is_err() {
                        return;
                    }
                    thread::sleep(pause);
                }
            }
            _ => http::answer(stream, 200, &kind, &content),
        }
    }

    /// Risposta di git, che del protocollo sa già tutto.
    fn run(&self, asked: Asked<'_>, request: &Request) -> Vec<u8> {
        let protocol = request.header("git-protocol").unwrap_or_default();
        let mut command = isolated_git(&self.root);
        command
            .args([asked.service, "--stateless-rpc"])
            .args(asked.is_list.then_some("--advertise-refs"))
            .arg(asked.repository)
            .env("GIT_PROTOCOL", protocol)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut process = command.spawn().expect("git must be installed");
        let mut input = process.stdin.take().expect("input of the process");
        let body = request.body.clone();
        // Chi serve può rispondere prima di aver letto tutto.
        let sending = thread::spawn(move || drop(input.write_all(&body)));
        let mut content = Vec::new();
        let output = process.stdout.take().expect("output of the process");
        let mut output = std::io::BufReader::new(output);
        output.read_to_end(&mut content).expect("answer of git");
        sending.join().expect("the request was delivered");
        process.wait().expect("git ends");
        if asked.is_list && !protocol.contains("version=2") {
            let service = format!("# service=git-{}\n", asked.service);
            let title = format!("{:04x}{service}0000", service.len() + 4);
            content.splice(..0, title.into_bytes());
        }
        content
    }
}

#[cfg(test)]
mod tests;
