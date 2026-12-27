//! Ciò che uno stash non ricorda, e ciò che cambia con le regole di un collega: tornando indietro deve tornare anche questo.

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
