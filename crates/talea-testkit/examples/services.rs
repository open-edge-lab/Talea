//! I due servizi finti come programma a sé, per le prove nel browser: `cargo run -p talea-testkit --example services`.
//!
//! Scrive i due indirizzi, poi esegue un comando per riga e risponde con una riga. Ogni comando comincia con il
//! servizio: `github` o `gitlab`.
//!
//! Come nel resto di questo crate, se qualcosa non va la prova si ferma subito.
#![allow(clippy::expect_used, clippy::panic)]

use std::io::{BufRead, Write, stdin, stdout};

use serde_json::{Value, json};
use talea_testkit::{HostingKind, HostingServer, TestCheck, TestObstacle, TestRequest};

fn main() {
    let github = started(HostingKind::GitHub);
    let gitlab = started(HostingKind::GitLab);
    say(&json!({ "github": github.address(), "gitlab": gitlab.address() }));
    for line in stdin().lock().lines().map_while(Result::ok) {
        let command: Value = serde_json::from_str(&line).expect("a command in JSON");
        let server = if command["service"] == "gitlab" {
            &gitlab
        } else {
            &github
        };
        say(&run(server, &command));
    }
}

fn say(answer: &Value) {
    let mut out = stdout().lock();
    writeln!(out, "{answer}").expect("somebody is listening");
    out.flush().expect("somebody is listening");
}

/// Un progetto con un collega che ha già proposto qualcosa.
fn started(kind: HostingKind) -> HostingServer {
    let server = HostingServer::start(kind);
    for (login, name) in [
        ("giulia", "Giulia Ferri"),
        ("bruno", "Bruno Conti"),
        ("sara", "Sara Riva"),
    ] {
        server.add_person(login, name);
    }
    // Sara resta con le iniziali.
    server.add_picture("giulia");
    server.add_picture("bruno");
    server.add_project("serra/firmware", true);
    server.commit("serra/firmware", "main", "alerts.txt", "one\ntwo\nthree\n");
    let topic = ("serra/firmware", "feature/alerts");
    server.commit(topic.0, topic.1, "alerts.txt", "one\nTWO\nthree\n");
    server.commit(topic.0, topic.1, "groups.txt", "greenhouse\n");
    server.add_request(TestRequest {
        project: "serra/firmware".to_owned(),
        number: 12,
        title: "Group notifications by greenhouse".to_owned(),
        body: "With more than one greenhouse the phone kept ringing.\n\nThey now arrive together."
            .to_owned(),
        author: "bruno".to_owned(),
        branch: "feature/alerts".to_owned(),
        checks: vec![
            ("build".to_owned(), TestCheck::Passed),
            ("test (windows)".to_owned(), TestCheck::Passed),
        ],
        asked: vec!["giulia".to_owned()],
        comments: 3,
        ..TestRequest::default()
    });
    server.commit("serra/firmware", "fix/relay", "relay.txt", "open\n");
    server.add_request(TestRequest {
        project: "serra/firmware".to_owned(),
        number: 9,
        title: "Close the boiler relay on shutdown".to_owned(),
        author: "sara".to_owned(),
        branch: "fix/relay".to_owned(),
        checks: vec![("test (linux)".to_owned(), TestCheck::Failed)],
        obstacle: Some(TestObstacle::ReviewMissing),
        ..TestRequest::default()
    });
    server
}

fn run(server: &HostingServer, command: &Value) -> Value {
    let text = |name: &str| command[name].as_str().unwrap_or_default();
    match text("do") {
        // Per raccontare un'altra storia: persone, un progetto copiato da un repository del disco, richieste.
        "add_person" => {
            server.add_person(text("login"), text("name"));
            if let Some(drawing) = command["drawing"].as_str() {
                let content = std::fs::read(drawing).expect("a drawing");
                server.add_drawing(text("login"), content);
            }
            Value::Null
        }
        "add_project" => {
            server.add_project(text("project"), false);
            let project = format!("{}.git", text("project"));
            let refs = ["+refs/heads/*:refs/heads/*", "+refs/tags/*:refs/tags/*"];
            let copy = ["fetch", "--quiet", text("from"), refs[0], refs[1]];
            json!(server.git().git(&project, &copy))
        }
        "add_request" => {
            server.add_request(asked_request(command));
            Value::Null
        }
        "confirm" => {
            server.confirm(text("code"), text("login"));
            Value::Null
        }
        "commit" => {
            let (project, branch) = (text("project"), text("branch"));
            json!(server.commit(project, branch, text("file"), text("content")))
        }
        "is_open" => {
            json!(server.request(number_in(command)).is_open)
        }
        "branches" => {
            let project = format!("{}.git", text("project"));
            let names = ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"];
            json!(
                server
                    .git()
                    .git(&project, &names)
                    .lines()
                    .collect::<Vec<_>>()
            )
        }
        other => panic!("{other:?} is not a command"),
    }
}

fn asked_request(command: &Value) -> TestRequest {
    let text = |name: &str| command[name].as_str().unwrap_or_default().to_owned();
    let list = |name: &str| -> Vec<String> {
        let found = command[name].as_array().into_iter().flatten();
        found
            .filter_map(|it| it.as_str().map(str::to_owned))
            .collect()
    };
    let checks = list("passed").into_iter();
    let running = list("running").into_iter();
    TestRequest {
        project: text("project"),
        number: number_in(command),
        title: text("title"),
        body: text("body"),
        author: text("author"),
        branch: text("branch"),
        checks: checks
            .map(|name| (name, TestCheck::Passed))
            .chain(running.map(|name| (name, TestCheck::Running)))
            .collect(),
        asked: list("asked"),
        ..TestRequest::default()
    }
}

fn number_in(command: &Value) -> u32 {
    let number = command["number"].as_u64().unwrap_or_default();
    u32::try_from(number).unwrap_or_default()
}
