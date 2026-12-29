//! Git si fa riconoscere con l'account collegato, senza che nessuno chieda una password e senza lasciarla in giro.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::panic, clippy::unwrap_used)]

mod team;

use std::time::Duration;

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::{HostingKind, HostingServer};

use self::team::Team;

const BOTH: [HostingKind; 2] = [HostingKind::GitHub, HostingKind::GitLab];

#[tokio::test]
async fn a_private_project_needs_no_password() {
    for kind in BOTH {
        let team = Team::on(kind).await;
        let id = team.open().await;
        let sent = team.publish(&id).await.unwrap();
        assert_eq!(sent["kind"], "done", "{sent}");
        assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));
        // Anche ciò che parte da solo.
        assert_eq!(team.fetch(&id, true).await, Ok(json!("done")));

        let folder = team.test.parent().join("again");
        let input = json!({ "address": team.address, "folder": folder });
        let cloned = team.call("repo.clone", input).await.unwrap();
        assert_eq!(cloned["files"]["kind"], "written", "{cloned}");
        assert_eq!(
            team.test
                .git(&["-C", "../again", "config", "remote.origin.url"]),
            team.address
        );
    }
}

/// Git consegna l'account che ha funzionato a tutti i portachiavi, e c'è chi lo scrive in chiaro in un file. Quello
/// collegato non deve passarci nemmeno per un attimo.
#[tokio::test]
async fn the_access_never_reaches_another_keychain() {
    for kind in BOTH {
        let team = Team::on(kind).await;
        let told = team.test.parent().join("told").display().to_string();
        let told = told.replace('\\', "/");
        team.use_keychain(&format!(
            "!f() {{ {{ echo \"step=$1\"; cat; }} >>'{told}'; }}; f"
        ));
        let id = team.open().await;
        assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
        assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));
        let told = std::fs::read_to_string(told).unwrap();
        assert!(
            !told.contains("access-") && !told.contains("password="),
            "{told}"
        );
        // Una volta sola: non sa nulla, e l'account collegato va bene.
        let steps: Vec<_> = told
            .lines()
            .filter(|line| line.starts_with("step="))
            .collect();
        assert_eq!(steps, ["step=get"], "{told}");
    }
}

/// Chi usa già un altro portachiavi non nota differenze: risponde lui.
#[tokio::test]
async fn the_keychain_of_git_answers_first() {
    let team = Team::on(HostingKind::GitHub).await;
    let id = team.open().await;
    // L'account collegato non vale più: se servisse, non si arriverebbe in fondo.
    team.service.expire_tokens();
    let personal = team.service.give_personal_token("giulia");
    let known = format!("giulia:{personal}");
    let keychain = team.use_plain_keychain(&[&known]);
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    let kept = std::fs::read_to_string(&keychain).unwrap();
    assert!(kept.contains(&personal), "it was not Talea's to remove");
}

/// Una password che non vale più va tolta da dov'è, come fa git. Dalla volta dopo basta l'account collegato.
#[tokio::test]
async fn an_old_password_leaves_its_place_to_the_account() {
    let team = Team::on(HostingKind::GitLab).await;
    let id = team.open().await;
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    let keychain = team.use_plain_keychain(&["giulia:changed-long-ago"]);
    // Un'altra Talea, che non sa ancora nulla dei portachiavi.
    let refused = team.fetch(&id, false).await;
    assert_eq!(
        refused,
        Ok(json!("done")),
        "the account was already known to work"
    );
    let kept = std::fs::read_to_string(&keychain).unwrap();
    assert!(kept.contains("changed-long-ago"));
}

/// Per ogni utente il suo portachiavi: chi scrive un account a mano, e vuole conservarlo, lo ritrova dal terminale.
#[tokio::test]
async fn a_written_account_goes_to_the_keychain_of_git() {
    let team = Team::on(HostingKind::GitHub).await;
    team.service.add_person("bruno", "Bruno Conti");
    let personal = team.service.give_personal_token("bruno");
    let id = team.open().await;
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    let other = team.address.replace("http://", "http://bruno@");
    team.test.git(&["remote", "set-url", "origin", &other]);
    let keychain = team.use_plain_keychain(&[]);
    let kept = || std::fs::read_to_string(&keychain).unwrap();
    for is_kept in [false, true] {
        let account = json!({
            "kind": "account", "user": "bruno", "password": personal, "isKept": is_kept,
        });
        let (asked, outcome) = team.fetch_answering(&id, account).await;
        assert_eq!(
            (&asked["user"], &asked["canBeKept"]),
            (&json!("bruno"), &json!(true))
        );
        assert_eq!(outcome, Ok(json!("done")));
        assert_eq!(kept().contains(&personal), is_kept, "{}", kept());
    }
    // Da ora lo conosce il portachiavi, e non si chiede più: nemmeno se intanto si è usato l'account collegato.
    let again = tokio::time::timeout(Duration::from_secs(60), team.fetch(&id, false));
    assert_eq!(again.await.unwrap(), Ok(json!("done")));
}

/// Un servizio può stare in una cartella di un server che ospita anche le pagine di altri. Git non sa tenere un account
/// in una cartella: basta un rinvio, o un indirizzo scritto bene, e lo consegna a loro. Quello collegato non lo riceve
/// mai, e risponde l'utente.
#[tokio::test]
async fn a_service_that_shares_its_host_never_gives_its_access_to_git() {
    let team = Team::at(HostingServer::start_in(HostingKind::GitLab, "/gitlab")).await;
    let id = team.open().await;
    team.test.git(&["remote", "add", "origin", &team.address]);
    let keychain = team.use_plain_keychain(&[]);
    for place in [
        "/gitlab/team/app.git",
        "/~mallory/trap.git",
        "/gitlab/../~mallory/trap.git",
        "/~mallory/page.php?/../../gitlab/team/app.git",
        "/~mallory/..%2fgitlab/team/app.git",
    ] {
        let address = team.service.address().replace("/gitlab", place);
        team.test.git(&["remote", "set-url", "origin", &address]);
        let (asked, outcome) = team.fetch_refusing(&id).await;
        assert_eq!(asked["kind"], "account", "{place}");
        assert_eq!(outcome, Err(ErrorCode::AccessDenied), "{place}");
    }
    assert_eq!(team.service.given_to_others(), Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(keychain).unwrap(), "");

    let personal = team.service.give_personal_token("giulia");
    team.test
        .git(&["remote", "set-url", "origin", &team.address]);
    let written = json!({
        "kind": "account", "user": "giulia", "password": personal, "isKept": false,
    });
    let (_, outcome) = team.fetch_answering(&id, written).await;
    assert_eq!(outcome, Ok(json!("done")));
}

/// Chi scrive un altro nome nell'indirizzo vuole un altro account.
#[tokio::test]
async fn another_name_in_the_address_is_another_account() {
    let team = Team::on(HostingKind::GitHub).await;
    let id = team.open().await;
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    let other = team.address.replace("http://", "http://bruno@");
    team.test.git(&["remote", "set-url", "origin", &other]);
    let (asked, outcome) = team.fetch_refusing(&id).await;
    assert_eq!(asked["user"], "bruno");
    assert_eq!(outcome, Err(ErrorCode::AccessDenied));
    let own = team.address.replace("http://", "http://Giulia@");
    team.test.git(&["remote", "set-url", "origin", &own]);
    assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));
}

/// Se il server non accetta più il permesso, la volta dopo Talea lo rinnova. Se non può, chiede all'utente.
#[tokio::test]
async fn a_refused_access_is_renewed_or_asked_for() {
    let team = Team::on(HostingKind::GitLab).await;
    let id = team.open().await;
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    team.service.expire_tokens();
    let refused = team.fetch(&id, false).await;
    assert_eq!(refused, Err(ErrorCode::AccessDenied));
    assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));

    team.service.forget_everyone();
    let refused = team.fetch(&id, false).await;
    assert_eq!(refused, Err(ErrorCode::AccessDenied));
    let accounts = team.call("account.list", json!({})).await.unwrap();
    assert_eq!(accounts[0]["state"], "not_accepted");
    let (asked, outcome) = team.fetch_refusing(&id).await;
    assert_eq!(asked["kind"], "account");
    assert_eq!(outcome, Err(ErrorCode::AccessDenied));
}
