//! Collegare e scollegare un account, e scegliere fra i suoi progetti.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{HostingKind, HostingServer};

use crate::{App, AppParts, Browser, FolderAccess, HostingServices, Settings, Vault};

struct Desk {
    app: App,
    github: HostingServer,
    gitlab: HostingServer,
    /// Pagine aperte nel browser.
    opened: Arc<Mutex<Vec<String>>>,
}

impl Desk {
    fn new() -> Self {
        let github = HostingServer::start(HostingKind::GitHub);
        let gitlab = HostingServer::start(HostingKind::GitLab);
        let opened = Arc::default();
        let parts = AppParts::of_this_computer(FolderAccess::Everywhere, Settings::forgetful());
        let app = App::new(AppParts {
            services: HostingServices::at((github.address(), gitlab.address())).unwrap(),
            vault: Vault::forgetful(),
            browser: Browser::Memory(Arc::clone(&opened)),
            ..parts
        });
        for server in [&github, &gitlab] {
            server.add_person("giulia", "Giulia Ferri");
        }
        Self {
            app,
            github,
            gitlab,
            opened,
        }
    }

    async fn call(&self, operation: &str, input: Value) -> Result<Value, ErrorCode> {
        let answer = self.app.call(operation, input).await;
        answer.map_err(|error| error.code)
    }

    async fn code(&self, service: &str) -> String {
        let offer = self
            .call("account.connect", json!({ "service": service }))
            .await;
        let offer = offer.unwrap();
        assert_eq!(offer["service"], service);
        offer["code"].as_str().unwrap().to_owned()
    }

    async fn accounts(&self) -> Value {
        self.call("account.list", json!({})).await.unwrap()
    }
}

#[tokio::test]
async fn an_account_is_connected_from_the_page_of_the_service() {
    let desk = Desk::new();
    for (service, server) in [("github", &desk.github), ("gitlab", &desk.gitlab)] {
        let code = desk.code(service).await;
        let page = json!({ "page": { "kind": "sign_in" } });
        desk.call("page.open", page).await.unwrap();
        let opened = desk.opened.lock().unwrap().pop().unwrap();
        assert!(opened.starts_with(server.address()), "{opened}");
        server.confirm(&code, "giulia");
        let outcome = desk.call("account.await", json!({ "code": code })).await;
        let expected = json!({
            "service": service,
            "server": server.address(),
            "person": { "login": "giulia", "name": "Giulia Ferri", "picture": null },
            "state": "valid",
        });
        let connected = json!({ "kind": "connected", "account": expected });
        assert_eq!(outcome, Ok(connected));
        let accounts = desk.accounts().await;
        assert_eq!(accounts.as_array().unwrap().last(), Some(&expected));
    }
    let server = json!({ "server": desk.github.address() });
    desk.call("account.disconnect", server.clone())
        .await
        .unwrap();
    assert_eq!(desk.accounts().await.as_array().unwrap().len(), 1);
    // Scollegarne uno che non c'è più non è un errore.
    desk.call("account.disconnect", server).await.unwrap();
}

#[tokio::test]
async fn the_user_can_change_their_mind_while_signing_in() {
    let desk = Desk::new();
    let code = desk.code("github").await;
    let awaiting = desk.call("account.await", json!({ "code": code }));
    let leaving = async {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        desk.call("account.interrupt", json!({})).await.unwrap();
    };
    let (outcome, ()) = tokio::join!(awaiting, leaving);
    assert_eq!(outcome, Ok(json!({ "kind": "interrupted" })));
    // Anche se poi sul sito conferma, non succede nulla.
    desk.github.confirm(&code, "giulia");
    let late = desk.call("account.await", json!({ "code": code })).await;
    assert_eq!(late, Ok(json!({ "kind": "interrupted" })));
    assert_eq!(desk.accounts().await, json!([]));
    assert_eq!(desk.github.given_tokens(), 0);
}

#[tokio::test]
async fn a_new_code_replaces_the_former_one() {
    let desk = Desk::new();
    let former = desk.code("github").await;
    let awaiting = desk.call("account.await", json!({ "code": former }));
    let starting_again = async {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        desk.code("gitlab").await
    };
    let (outcome, code) = tokio::join!(awaiting, starting_again);
    assert_eq!(outcome, Ok(json!({ "kind": "interrupted" })));
    desk.gitlab.refuse(&code);
    let refused = desk.call("account.await", json!({ "code": code })).await;
    assert_eq!(refused, Ok(json!({ "kind": "refused" })));
}

#[tokio::test]
async fn a_token_created_by_hand_connects_an_account() {
    let desk = Desk::new();
    let token = desk.gitlab.give_personal_token("giulia");
    let connect = |server: &str, token: &str| {
        let input = json!({ "service": "gitlab", "server": server, "token": token });
        desk.call("account.connect_with_token", input)
    };
    let wrong = connect(desk.gitlab.address(), "wrong").await;
    assert_eq!(wrong, Err(ErrorCode::AccountNotAccepted));
    assert_eq!(desk.accounts().await, json!([]));
    // Su un'altra rete lo potrebbe leggere chiunque.
    let exposed = connect("http://gitlab.example.com", &token).await;
    assert_eq!(exposed, Err(ErrorCode::OperationInputInvalid));

    let account = connect(desk.gitlab.address(), &format!(" {token}\n")).await;
    assert_eq!(account.unwrap()["person"]["login"], "giulia");
    assert_eq!(desk.accounts().await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn the_projects_of_an_account_are_listed() {
    let desk = Desk::new();
    let server = desk.github.address();
    let list = |after: Value| {
        let input = json!({ "server": server, "after": after });
        desk.call("project.list", input)
    };
    assert_eq!(list(Value::Null).await, Err(ErrorCode::AccountNotConnected));
    for name in ["app", "site", "firmware", "orders"] {
        desk.github.add_project(&format!("team/{name}"), true);
    }
    let token = desk.github.give_personal_token("giulia");
    let input = json!({ "service": "github", "server": server, "token": token });
    desk.call("account.connect_with_token", input)
        .await
        .unwrap();
    let first = list(Value::Null).await.unwrap();
    assert_eq!(first["projects"][0]["path"], "team/app");
    assert_eq!(first["projects"][0]["isPrivate"], true);
    let end = list(first["next"].clone()).await.unwrap();
    assert_eq!(end["projects"][0]["path"], "team/orders");
    assert_eq!(end["next"], Value::Null);
}

#[tokio::test]
async fn the_page_of_the_permissions_belongs_to_the_service() {
    let desk = Desk::new();
    let open = |server: &str| {
        let page = json!({ "kind": "permissions", "server": server });
        desk.call("page.open", json!({ "page": page }))
    };
    open(desk.github.address()).await.unwrap();
    let opened = desk.opened.lock().unwrap().pop().unwrap();
    let expected = format!(
        "{}/settings/connections/applications/talea-test",
        desk.github.address()
    );
    assert_eq!(opened, expected);
    let unknown = open("https://example.com").await;
    assert_eq!(unknown, Err(ErrorCode::BrowserNotOpened));
    let nothing_going_on = desk
        .call("page.open", json!({ "page": { "kind": "sign_in" } }))
        .await;
    assert_eq!(nothing_going_on, Err(ErrorCode::BrowserNotOpened));
}
