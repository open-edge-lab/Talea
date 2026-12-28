//! Ciò che uno stash non ricorda, e ciò che cambia con le regole di un collega: tornando indietro deve tornare anche
//! questo.

use serde_json::json;

use super::{lines, undo};

/// Con `git add -N` lo stage conosce solo il nome di un file nuovo.
#[tokio::test]
async fn a_file_only_announced_is_announced_again() {
    for way in ["merge", "rebase"] {
        let team = super::team().await;
        let bench = &team.bench;
        bench.test.write("other.txt", &lines(&[(5, "MINE")]));
        bench.test.commit("Mine");
        team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        // Questa è d'intralcio.
        bench.test.write("shared.txt", &lines(&[(11, "WORK")]));
        bench.test.write("new.txt", "WORK\n");
        bench.test.git(&["add", "--intent-to-add", "new.txt"]);
        let before = bench.picture();
        assert_eq!(team.pull(way).await["kind"], "done", "{way}");
        let status = bench.test.git(&["status", "--porcelain"]);
        assert_eq!(status, " A new.txt\n M shared.txt", "{way}");
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{way}");
    }
}

/// Riapplicando il mio commit git riscrive anche il mio file, con i fine riga che ha scelto il collega.
#[tokio::test]
async fn my_files_come_back_with_their_line_endings() {
    let team = super::team().await;
    let bench = &team.bench;
    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
    team.colleague_sends(".gitattributes", "* text eol=crlf\n");
    team.fetch().await;
    let before = bench.picture();
    assert_eq!(team.pull("rebase").await["kind"], "done");
    assert_eq!(bench.text("mine.txt").as_deref(), Some("mine\r\n"));
    undo(bench).await;
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    assert_eq!(bench.picture(), before);
}

/// In stage ho un file con un altro nome, e nella cartella l'ho cambiato ancora. Il collega ha cambiato quello di
/// prima: se in stage tornasse la mia versione così com'era, il prossimo commit toglierebbe le sue righe.
#[tokio::test]
async fn a_renamed_file_in_stage_takes_in_what_arrived() {
    for way in ["merge", "rebase"] {
        let team = super::team().await;
        let bench = &team.bench;
        bench.test.write("mine.txt", "mine\n");
        bench.test.commit("Mine");
        team.colleague_sends("shared.txt", &lines(&[(11, "THEIRS")]));
        team.fetch().await;
        bench.test.git(&["mv", "shared.txt", "moved.txt"]);
        bench.test.write("moved.txt", &lines(&[(2, "WORK")]));
        let before = bench.picture();
        assert_eq!(team.pull(way).await["kind"], "done", "{way}");
        let joined = lines(&[(2, "WORK"), (11, "THEIRS")]);
        assert_eq!(bench.text("moved.txt").unwrap(), joined, "{way}");
        let staged = bench.test.git(&["show", ":moved.txt"]) + "\n";
        assert_eq!(staged, lines(&[(11, "THEIRS")]), "{way}");
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{way}");
    }
}

/// Il collega ha creato una cartella con il nome di un mio file nuovo, che era in stage e che poi ho cambiato.
#[tokio::test]
async fn a_folder_in_the_place_of_a_staged_file_is_not_removed() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague_sends("new.txt/inner.txt", "theirs\n");
    team.fetch().await;
    bench.test.write("new.txt", "STAGED\n");
    bench.test.git(&["add", "new.txt"]);
    bench.test.write("new.txt", "WORK\n");
    let before = bench.picture();
    for is_abandoned in [true, false] {
        assert_eq!(team.pull("merge").await["kind"], "conflicts");
        let removed = ["diff", "--cached", "--name-only", "--diff-filter=D", "HEAD"];
        assert_eq!(bench.test.git(&removed), "");
        assert_eq!(bench.text("new.txt/inner.txt").as_deref(), Some("theirs\n"));
        if is_abandoned {
            bench.call("paused.abort", json!({})).await;
        } else {
            let status = bench.status().await;
            let name = &status["conflicted"][0]["path"];
            assert_eq!(
                bench.text(name.as_str().unwrap()).as_deref(),
                Some("WORK\n")
            );
            let mine = json!({ "path": name, "side": "theirs" });
            bench.call("conflict.choose", mine).await;
            // La versione che era in stage resta solo nello stash.
            let outcome = bench.call("paused.continue", json!({})).await;
            assert_eq!(outcome["isWorkStashed"], true);
            undo(bench).await;
        }
        assert_eq!(bench.picture(), before, "abandoned: {is_abandoned}");
    }
}
