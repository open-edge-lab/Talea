//! Un servizio finto, come GitHub o GitLab, che risponde solo a questo computer e sa anche comportarsi male.
//!
//! Di una domanda controlla ogni campo: se l'interfaccia vera ne chiede uno che non c'è, o ne legge uno che non ha
//! chiesto, la prova fallisce.

mod github;
mod github_rest;
mod gitlab;
mod gitlab_rest;
mod graphql;
mod people;
mod projects;
mod requests;
mod sign_in;
#[cfg(test)]
mod tests;
mod writing;

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use serde_json::Value;

use self::people::People;
use self::projects::TestProject;
pub use self::requests::{TestCheck, TestObstacle, TestOpinion, TestRequest};
use self::sign_in::Accesses;
use crate::git_server::{GitServer, is_for_git};
use crate::http::{self, Request};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostingKind {
    GitHub,
    GitLab,
}

/// Che cosa va storto, da qui in poi.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum HostingMischief {
    #[default]
    None,
    /// Riceve la richiesta e non risponde più.
    Hangs,
    /// Rifiuta tutto con questo codice, e questo testo.
    Refuses(u16, String),
    /// Risponde con una pagina, come fanno le reti degli alberghi.
    SendsAPage,
    /// Risponde con questi byte, senza dire prima quanti sono.
    SendsTooMuch(usize),
    /// La connessione cade a metà della risposta.
    FallsHalfWay,
    /// Dice di chiedere a qualcun altro.
    RedirectsTo(String),
}

/// Risposta a una richiesta: codice, intestazioni e contenuto.
#[derive(Debug)]
struct Reply {
    code: u16,
    headers: String,
    content: Vec<u8>,
}

impl Reply {
    fn json(code: u16, content: &Value) -> Self {
        Self {
            code,
            headers: "Content-Type: application/json\r\n".to_owned(),
            content: content.to_string().into_bytes(),
        }
    }

    fn not_found() -> Self {
        Self::json(404, &serde_json::json!({ "message": "Not Found" }))
    }
}

#[derive(Debug)]
struct Site {
    kind: HostingKind,
    /// Da dove comincia, come `http://127.0.0.1:1234`.
    address: String,
    /// Cartella in cui si trova, come `/gitlab`. Di solito nessuna.
    folder: String,
    mischief: HostingMischief,
    /// Richieste ricevute. Quelle in GraphQL hanno in fondo il loro nome.
    requests: Vec<String>,
    /// Password arrivate a chi sta sullo stesso server, ma in un'altra cartella.
    given_to_others: Vec<String>,
    people: People,
    projects: Vec<TestProject>,
    change_requests: Vec<TestRequest>,
    accesses: Accesses,
    git: Arc<GitServer>,
}

/// Finisce insieme alla prova.
#[derive(Debug)]
pub struct HostingServer {
    address: String,
    site: Arc<Mutex<Site>>,
    git: Arc<GitServer>,
}

impl HostingServer {
    pub fn start(kind: HostingKind) -> Self {
        Self::start_in(kind, "")
    }

    /// Come [`Self::start`], in una cartella di un server, come `/gitlab`. Nelle altre ci sono pagine di estranei, che
    /// chiedono sempre una password.
    pub fn start_in(kind: HostingKind, folder: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
        let port = listener.local_addr().expect("address of the server").port();
        let address = format!("http://127.0.0.1:{port}{folder}");
        let git = Arc::new(GitServer::start());
        let site = Arc::new(Mutex::new(Site {
            kind,
            address: address.clone(),
            folder: folder.to_owned(),
            mischief: HostingMischief::None,
            requests: Vec::new(),
            given_to_others: Vec::new(),
            people: People::default(),
            projects: Vec::new(),
            change_requests: Vec::new(),
            git: Arc::clone(&git),
            accesses: Accesses::default(),
        }));
        // Il processo della prova finisce senza aspettarlo. Se il servizio fosse suo, nessuno ne eliminerebbe la cartella.
        let (served, repositories) = (Arc::downgrade(&site), Arc::downgrade(&git));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (Some(site), Some(git)) = (served.upgrade(), repositories.upgrade()) else {
                    return;
                };
                thread::spawn(move || serve(&site, &git, stream));
            }
        });
        Self { address, site, git }
    }

    pub fn kind(&self) -> HostingKind {
        self.site().kind
    }

    /// Da dove comincia il servizio.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Password che ha ricevuto chi sta sullo stesso server, fuori dalla cartella di questo.
    pub fn given_to_others(&self) -> Vec<String> {
        self.site().given_to_others.clone()
    }

    pub fn misbehave(&self, mischief: HostingMischief) {
        self.site().mischief = mischief;
    }

    /// Richieste ricevute, come `POST /api/graphql Viewer`.
    pub fn requests(&self) -> Vec<String> {
        self.site().requests.clone()
    }

    fn site(&self) -> MutexGuard<'_, Site> {
        lock(&self.site)
    }
}

fn lock(site: &Mutex<Site>) -> MutexGuard<'_, Site> {
    site.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(site: &Mutex<Site>, git: &GitServer, mut stream: TcpStream) {
    if let Some(request) = Request::read(&mut stream) {
        respond(site, git, request, &mut stream);
        http::close(stream);
    }
}

fn respond(site: &Mutex<Site>, git: &GitServer, mut request: Request, stream: &mut TcpStream) {
    let asks = "WWW-Authenticate: Basic realm=\"Talea test\"\r\n";
    let folder = lock(site).folder.clone();
    let Some(path) = request.path.strip_prefix(&folder).map(str::to_owned) else {
        lock(site).given_to_others.extend(request.password());
        http::answer(stream, 401, asks, b"");
        return;
    };
    request.path = path;
    let mischief = {
        let mut site = lock(site);
        let name = graphql::name_of(&request);
        let name = name.map_or_else(String::new, |name| format!(" {name}"));
        site.requests.push(format!("{}{name}", request.line()));
        site.mischief.clone()
    };
    if is_for_git(&request) {
        // La risposta di git può durare: nel frattempo il servizio risponde ad altri.
        let is_known = lock(site).lets_git_in(&request);
        if is_known {
            git.respond(&request, stream);
        } else {
            http::answer(stream, 401, asks, b"");
        }
        return;
    }
    let page = "Content-Type: text/html\r\n";
    match mischief {
        HostingMischief::None => {
            let Reply {
                code,
                headers,
                content,
            } = lock(site).answer(&request);
            http::answer(stream, code, &headers, &content);
        }
        HostingMischief::Hangs => http::wait_until_closed(stream),
        HostingMischief::Refuses(code, text) => {
            http::answer(stream, code, "", text.as_bytes());
        }
        HostingMischief::SendsAPage => {
            http::answer(stream, 200, page, b"<html>Welcome to the hotel</html>");
        }
        HostingMischief::SendsTooMuch(bytes) => {
            // Chi ascolta può andarsene prima della fine.
            let head = "HTTP/1.1 200 Answer\r\nConnection: close\r\n\r\n\"";
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&vec![b'x'; bytes]);
        }
        HostingMischief::FallsHalfWay => {
            let content = lock(site).answer(&request).content;
            http::start(stream, 200, "", content.len() + 1);
            let _ = stream.write_all(&content[..content.len() / 2]);
        }
        HostingMischief::RedirectsTo(place) => {
            let headers = format!("Location: {place}\r\n");
            http::answer(stream, 307, &headers, b"");
        }
    }
}

/// Un'immagine vera, di un punto solo.
const PICTURE: &[u8] = include_bytes!("picture.png");

impl Site {
    fn answer(&mut self, request: &Request) -> Reply {
        if request.path.starts_with("/pictures/") {
            assert!(
                request.header("authorization").is_none(),
                "a picture does not need a token"
            );
            let drawing = self.people.drawing_at(&request.path);
            return Reply {
                code: 200,
                headers: "Content-Type: image/png\r\n".to_owned(),
                content: drawing.cloned().unwrap_or_else(|| PICTURE.to_vec()),
            };
        }
        match self.kind {
            HostingKind::GitHub => self.answer_as_github(request),
            HostingKind::GitLab => self.answer_as_gitlab(request),
        }
    }

    /// Chi fa la richiesta, se il suo token vale ancora.
    fn caller(&self, request: &Request) -> Option<String> {
        let token = request.header("authorization")?.strip_prefix("Bearer ")?;
        self.accesses.login_of(token)
    }
}
