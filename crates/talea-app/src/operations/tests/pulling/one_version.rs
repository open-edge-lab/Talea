//! Un team può dire a git di tenere sempre la propria versione di un file, con `merge=ours`. Vale per i commit: una
//! modifica non ancora registrata non è in nessun altro posto, e sparirebbe senza dirlo.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::{Team, lines, undo};

const NAME: &str = "packages.lock";

async fn team() -> Team {
    let test = TestRepository::with_commit();
    test.write(".gitattributes", "*.lock merge=ours\n");
    for name in [NAME, "shared.txt"] {
        test.write(name, &lines(&[]));
    }
    test.commit("Second");
    test.git(&["config", "merge.ours.driver", "true"]);
    let team = Team::sharing(test).await;
    team.bench.trust().await;
    team
}

#[tokio::test]
async fn my_work_comes_back_with_theirs() {
    for way in ["merge", "rebase"] {
        let team = team().await;
        let bench = &team.bench;
        team.colleague_sends(NAME, &lines(&[(11, "THEIRS")]));
        bench.test.write(NAME, &lines(&[(2, "WORK")]));
        team.fetch().await;
        let before = bench.picture();
        assert_eq!(team.pull(way).await["kind"], "done", "{way}");
        let joined = lines(&[(2, "WORK"), (11, "THEIRS")]);
        assert_eq!(bench.text(NAME).unwrap(), joined, "{way}");
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{way}");
    }
}

/// Dove abbiamo cambiato la stessa riga sceglie l'utente, e il resto rimane.
#[tokio::test]
async fn a_clash_shows_both_versions() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends(NAME, &lines(&[(2, "THEIRS"), (11, "ELSEWHERE")]));
    bench.test.write(NAME, &lines(&[(2, "WORK")]));
    team.fetch().await;
    let before = bench.picture();
    let shows_both = || {
        let text = bench.text(NAME).unwrap();
        for word in ["<<<<<<<", "WORK", "THEIRS", "ELSEWHERE"] {
            assert!(text.contains(word), "{word} is not in {text}");
        }
    };
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    shows_both();
    let choice = json!({ "path": NAME, "side": "theirs" });
    bench.call("conflict.choose", choice).await;
    let mine = lines(&[(2, "WORK"), (11, "ELSEWHERE")]);
    assert_eq!(bench.text(NAME).unwrap(), mine);
    bench.call("conflict.reopen", json!({ "path": NAME })).await;
    shows_both();
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Il pull è cominciato dal terminale, che ha messo da parte la modifica: git la rimette quando in Talea si conclude.
#[tokio::test]
async fn what_the_terminal_put_aside_comes_back_too() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.write("shared.txt", &lines(&[(2, "MINE")]));
    bench.test.commit("Mine");
    team.colleague.write(NAME, &lines(&[(11, "THEIRS")]));
    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    bench.test.write(NAME, &lines(&[(2, "WORK")]));
    bench.terminal(&["pull", "--no-rebase", "--no-edit", "--autostash"]);
    let choice = json!({ "path": "shared.txt", "side": "ours" });
    bench.call("conflict.choose", choice).await;
    assert_eq!(
        bench.call("paused.continue", json!({})).await["kind"],
        "done"
    );
    let joined = lines(&[(2, "WORK"), (11, "THEIRS")]);
    assert_eq!(bench.text(NAME).unwrap(), joined);
}

/// Rimettendo ciò che il terminale aveva messo da parte, git può lasciare un conflitto senza nulla in pausa. Scelta una
/// versione è finita: l'elenco non offre di riaprirlo, e si torna indietro con Annulla.
#[tokio::test]
async fn a_choice_with_nothing_paused_can_be_undone() {
    const FILE: &str = "shared.txt";
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends(FILE, &lines(&[(2, "THEIRS")]));
    bench.test.write(FILE, &lines(&[(2, "WORK")]));
    bench.terminal(&["pull", "--no-rebase", "--no-edit", "--autostash"]);
    let status = bench.status().await;
    assert!(status["paused"].is_null());
    assert_eq!(status["conflicted"][0]["path"], FILE);
    let before = bench.picture();
    for side in ["ours", "theirs"] {
        let choice = json!({ "path": FILE, "side": side });
        bench.call("conflict.choose", choice).await;
        assert_eq!(bench.status().await["resolved"], json!([]));
        let file = json!({ "path": FILE });
        assert_eq!(
            bench.refused("conflict.reopen", file).await,
            ErrorCode::FilesChanged
        );
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{side}");
    }
}

/// Con `rerere` git ricorda come si è risolto uno scontro, e la volta dopo lo risolve da sé: Talea lo chiede lo stesso.
#[tokio::test]
async fn a_clash_already_solved_once_is_asked_again() {
    let team = team().await;
    let bench = &team.bench;
    for key in ["rerere.enabled", "rerere.autoupdate"] {
        bench.test.git(&["config", key, "true"]);
    }
    bench.trust().await;
    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    team.fetch().await;
    let before = bench.picture();
    for _ in 0..2 {
        assert_eq!(team.pull("merge").await["kind"], "conflicts");
        let choice = json!({ "path": "shared.txt", "side": "ours" });
        bench.call("conflict.choose", choice).await;
        // Impara adesso, come quando si crea un commit.
        bench.terminal(&["rerere"]);
        assert_eq!(
            bench.call("paused.continue", json!({})).await["kind"],
            "done"
        );
        undo(bench).await;
        assert_eq!(bench.picture(), before);
    }
}
