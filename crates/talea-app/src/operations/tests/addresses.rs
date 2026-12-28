//! Indirizzi di remoti: quelli che scrive l'utente, e quelli scritti da chi ha preparato il repository.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{TestRepository, link_folder};

use super::bench::Bench;
use crate::{FolderAccess, Settings};

/// Una cartella del PC da usare come remoto, con un hook che lascia una traccia.
fn with_a_folder_beside() -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["init", "--quiet", "--bare", "../upstream.git"]);
    let hook = test.parent().join("upstream.git/hooks/post-update");
    test.write("hook", "#!/bin/sh\n: > ../started\n");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::rename(test.work_tree().join("hook"), &hook).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    test
}

async fn publish(bench: &Bench) -> Result<Value, ErrorCode> {
    let to = json!({ "remote": "origin", "name": "main" });
    let sent = bench.try_call("push.publish", to).await;
    sent.map(|sent| sent["kind"].clone())
}

/// Inviando a una cartella partono i suoi hook: se l'ha scelta il repository, prima l'utente deve vederla.
#[tokio::test]
async fn hooks_of_a_folder_wait_for_the_user() {
    let bench = Bench::new(with_a_folder_beside()).await;
    let started = bench.test.parent().join("started");
    bench
        .test
        .git(&["remote", "add", "origin", "../upstream.git"]);
    assert_eq!(publish(&bench).await, Err(ErrorCode::ProgramsNotTrusted));
    let fetch = json!({ "remote": null, "isAutomatic": false });
    let fetched = bench.try_call("remote.fetch", fetch).await;
    assert_eq!(fetched, Err(ErrorCode::ProgramsNotTrusted));
    assert!(!started.exists());

    // Se invece l'ha scritta l'utente in Talea, non c'è nulla da chiedergli.
    bench.test.git(&["remote", "remove", "origin"]);
    let add = json!({ "name": "team", "address": "../upstream.git" });
    bench.call("remote.add", add).await;
    let rename = json!({ "name": "team", "newName": "origin" });
    bench.call("remote.rename", rename).await;
    assert_eq!(publish(&bench).await, Ok(json!("done")));
    assert!(started.exists());

    // Vale per quell'indirizzo, non per un altro.
    bench
        .test
        .git(&["config", "remote.origin.url", "../other.git"]);
    assert_eq!(publish(&bench).await, Err(ErrorCode::ProgramsNotTrusted));
    let back = json!({ "name": "origin", "address": "../upstream.git" });
    let refused = bench.try_call("remote.change_url", back).await;
    assert_eq!(refused, Err(ErrorCode::ProgramsNotTrusted));
}

/// Una cartella ammessa può portare altrove, e anche questo può arrivare con un clone.
#[tokio::test]
async fn a_folder_that_leads_elsewhere_is_not_a_remote() {
    let test = TestRepository::with_commit();
    let outside = TestRepository::with_commit();
    let secret = outside.work_tree().join(".git");
    let secret = secret.to_str().unwrap();
    let place = |name: &str, content: &str| {
        let file = test.parent().join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    };
    place("bridge/.git", &format!("gitdir: {secret}\n"));
    place("plain/HEAD", "ref: refs/heads/main\n");
    place("plain/commondir", secret);
    place("beside.git", &format!("gitdir: {secret}\n"));
    place("beside/notes.txt", "");
    test.git(&["init", "--quiet", "--bare", "../borrowed.git"]);
    place(
        "borrowed.git/objects/info/alternates",
        &format!("{secret}/objects\n"),
    );
    std::fs::create_dir_all(test.work_tree().join("~/private")).unwrap();
    test.git(&["init", "--quiet", "--bare", "../upstream.git"]);
    for name in [
        "quoted.git",
        "nested.git",
        "middle.git",
        "deep.git",
        "endless.git",
    ] {
        test.git(&["init", "--quiet", "--bare", &format!("../{name}")]);
    }
    let alternates = "objects/info/alternates";
    let quoted = format!("\"{}/objects\"\n", secret.replace('\\', "/"));
    place(&format!("quoted.git/{alternates}"), &quoted);
    place(
        &format!("nested.git/{alternates}"),
        "../../middle.git/objects\n",
    );
    place(
        &format!("middle.git/{alternates}"),
        &format!("{secret}/objects\n"),
    );
    let heads = test.parent().join("deep.git/refs/heads");
    std::fs::remove_dir_all(&heads).unwrap();
    link_folder(&outside.work_tree().join(".git/refs/heads"), &heads);
    place("endless.git/commondir", &"x".repeat(100_000));
    // La stessa cartella è una che git scarta, e poi quella a cui rimanda un'altra.
    place("twice/notes.txt", "");
    for name in ["objects", "refs"] {
        let secret = outside.work_tree().join(".git").join(name);
        link_folder(&secret, &test.parent().join("twice").join(name));
    }
    place("twice.git/HEAD", "ref: refs/heads/main\n");
    place("twice.git/commondir", "../twice\n");
    // Un file che si chiama come l'indirizzo di un server.
    let known = format!("{secret}/HEAD").replace('\\', "/");
    let file = if cfg!(windows) {
        known.replacen(":/", "://", 1)
    } else {
        std::fs::create_dir(test.work_tree().join("x:")).unwrap();
        format!("x:/{}{known}", "/..".repeat(40))
    };

    let settings = Settings::forgetful();
    let allowed = FolderAccess::within(vec![test.parent().to_owned()]).await;
    let app = super::app(allowed.unwrap(), &settings);
    let id = super::open(&app, &test).await;
    let add = async |address: &str| {
        let input = json!({ "repository": id, "name": "x", "address": address });
        let answer = app.call("remote.add", input).await;
        answer.map_err(|error| error.code)
    };
    for address in [
        "../bridge",
        "../plain",
        "../beside",
        "../borrowed.git",
        "~/private",
        "../beside/",
        "../quoted.git",
        "../nested.git",
        "../deep.git",
        "../endless.git",
        "../twice",
        file.as_str(),
        "../upstream@[x]/../../../../private",
    ] {
        let refused = add(address).await;
        assert_eq!(
            refused,
            Err(ErrorCode::RepositoryOutsideAllowedRoots),
            "{address}"
        );
    }
    assert_eq!(add("../nothing").await, Err(ErrorCode::PathNotFound));
    assert_eq!(add("../upstream").await, Ok(Value::Null));
}

/// Fra i posti in cui git guarda ce n'è uno accanto alla cartella ammessa: se lì non c'è nulla non conta.
#[tokio::test]
async fn an_allowed_repository_is_a_remote_even_by_itself() {
    let test = TestRepository::with_commit();
    test.git(&["init", "--quiet", "--bare", "../upstream.git"]);
    let upstream = test.parent().join("upstream.git");
    let settings = Settings::forgetful();
    let allowed = vec![test.work_tree().to_owned(), upstream];
    let app = super::app(FolderAccess::within(allowed).await.unwrap(), &settings);
    let id = super::open(&app, &test).await;
    for (name, address) in [("one", "../upstream.git"), ("two", "../upstream.git/")] {
        let input = json!({ "repository": id, "name": name, "address": address });
        assert_eq!(app.call("remote.add", input).await.unwrap(), Value::Null);
    }
}

/// Attraverso un remoto si leggerebbero, e si scriverebbero, anche le cartelle che non sono ammesse.
#[tokio::test]
async fn a_remote_does_not_lead_out_of_the_allowed_folders() {
    let test = TestRepository::with_commit();
    test.git(&["init", "--quiet", "--bare", "../upstream.git"]);
    let outside = TestRepository::with_commit();
    let secret = outside.work_tree().to_str().unwrap().to_owned();
    let settings = Settings::forgetful();
    let allowed = FolderAccess::within(vec![test.parent().to_owned()]).await;
    let app = super::app(allowed.unwrap(), &settings);
    let id = super::open(&app, &test).await;
    let refused = async |operation: &str, input: Value| {
        let answer = app.call(operation, input).await;
        answer.map_err(|error| error.code)
    };
    let forbidden = Err(ErrorCode::RepositoryOutsideAllowedRoots);

    let clone = json!({ "address": secret, "folder": test.parent().join("copy") });
    assert_eq!(refused("repo.clone", clone).await, forbidden);
    assert!(!test.parent().join("copy").exists());
    let add = |address: &str| json!({ "repository": id, "name": "x", "address": address });
    assert_eq!(refused("remote.add", add(&secret)).await, forbidden);
    let file = format!(
        "file:///{}",
        secret.replace('\\', "/").trim_start_matches('/')
    );
    assert_eq!(refused("remote.add", add(&file)).await, forbidden);
    assert_eq!(
        refused("remote.add", add("../upstream.git")).await,
        Ok(Value::Null)
    );
    let change = json!({ "repository": id, "name": "x", "address": secret });
    assert_eq!(refused("remote.change_url", change).await, forbidden);
    // Può averlo scritto anche qualcun altro.
    test.git(&["config", "remote.x.url", &secret]);
    let fetch = json!({ "repository": id, "remote": "x", "isAutomatic": false });
    assert_eq!(refused("remote.fetch", fetch).await, forbidden);
}
