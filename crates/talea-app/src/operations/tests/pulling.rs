//! Ricevere i commit dei colleghi, con o senza lavoro in corso.

mod abandoning;
mod author;
mod chance;
pub mod choosing;
mod colleagues;
mod combinations;
mod composed_files;
mod details;
mod encounter;
mod finishing;
mod gone;
mod interruptions;
mod many;
pub mod notebooks;
mod one_version;
mod outside_the_cone;
mod real_merges;
mod refusals;
mod shapes;
mod state;
mod tools;
mod trial;
mod troubles;
mod unreliable;
mod untracked_again;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::Bench;
use super::team::Team;

/// Dodici righe, di cui alcune cambiate.
pub fn lines(changed: &[(usize, &str)]) -> String {
    let line = |number: usize| {
        let mine = changed.iter().find(|(known, _)| *known == number);
        mine.map_or_else(
            || format!("line {number}\n"),
            |(_, text)| format!("{text}\n"),
        )
    };
    (1..=12).map(line).collect()
}

/// `shared.txt`, `other.txt` e `third.txt` ci sono da entrambe le parti.
pub async fn team() -> Team {
    let test = TestRepository::with_commit();
    for name in ["shared.txt", "other.txt", "third.txt"] {
        test.write(name, &lines(&[]));
    }
    test.write(".gitignore", "*.env\n");
    test.commit("Second");
    Team::sharing(test).await
}

fn received(count: u64) -> Value {
    json!({
        "kind": "done",
        "from": "origin/main",
        "received": count,
        "withdrawn": 0,
        "isWorkStashed": false,
        "keptInTrash": [],
    })
}

impl Team {
    pub async fn pull(&self, way: &str) -> Value {
        self.bench.call(&format!("pull.{way}"), json!({})).await
    }

    async fn pull_refused(&self, way: &str) -> ErrorCode {
        let refused = self.bench.try_call(&format!("pull.{way}"), json!({})).await;
        refused.expect_err(way)
    }
}

async fn undo(bench: &Bench) {
    bench.call("undo.last", json!({})).await;
}

#[tokio::test]
async fn the_branch_moves_forward_and_comes_back() {
    let team = team().await;
    let bench = &team.bench;
    assert_eq!(team.pull("merge").await, json!({ "kind": "up_to_date" }));
    team.colleague_sends("one.txt", "theirs\n");
    team.colleague_sends("two.txt", "theirs\n");
    // Ciò che si sa del remoto resta anche tornando indietro.
    team.fetch().await;
    let before = bench.picture();
    for way in ["merge", "rebase", "start"] {
        assert_eq!(team.pull(way).await, received(2), "{way}");
        assert_eq!(bench.text("two.txt").as_deref(), Some("theirs\n"));
        assert_eq!(bench.next_undo().await, "pulled");
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{way}");
    }
}

#[tokio::test]
async fn both_stories_are_joined() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends("theirs.txt", "theirs\n");
    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
    team.fetch().await;
    let before = bench.picture();

    assert_eq!(team.pull("merge").await, received(1));
    // Come lo scriverebbe git, che toglie `.git`.
    let url = team.server.url("team");
    let expected = format!("Merge branch 'main' of {url}");
    assert_eq!(bench.test.git(&["log", "-1", "--format=%s"]), expected);
    undo(bench).await;
    assert_eq!(bench.picture(), before);

    assert_eq!(team.pull("rebase").await, received(1));
    assert!(bench.subjects().starts_with("Mine, Change theirs.txt, "));
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// Senza chiedere altro vale la configurazione di git, come dal terminale.
#[tokio::test]
async fn the_configuration_says_how_to_join() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends("theirs.txt", "theirs\n");
    team.fetch().await;
    let parents = || {
        let parents = bench.test.git(&["log", "-1", "--format=%p"]);
        parents.split(' ').count()
    };
    bench.test.git(&["config", "merge.ff", "false"]);
    assert_eq!(team.pull("start").await, received(1));
    assert_eq!(parents(), 2);
    undo(bench).await;
    bench.test.git(&["config", "merge.ff", "true"]);
    assert_eq!(team.pull("start").await, received(1));
    assert_eq!(parents(), 1);
    undo(bench).await;

    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
    assert_eq!(team.pull("start").await, received(1));
    assert_eq!(parents(), 2);
    undo(bench).await;
    bench.test.git(&["config", "pull.ff", "only"]);
    let before = bench.picture();
    assert_eq!(
        team.pull_refused("start").await,
        ErrorCode::CannotFastForward
    );
    assert_eq!(bench.picture(), before);
    bench.test.git(&["config", "pull.rebase", "true"]);
    assert_eq!(team.pull("start").await, received(1));
    assert!(bench.subjects().starts_with("Mine, Change theirs.txt, "));
}

/// Il caso di tutti i giorni: qualche file cambiato e non ancora in un commit, mentre i colleghi ne inviano altri.
#[tokio::test]
async fn work_in_progress_goes_back_where_it_was() {
    for way in ["merge", "rebase"] {
        for is_apart in [false, true] {
            let team = team().await;
            let bench = &team.bench;
            if is_apart {
                bench.test.write("mine.txt", "mine\n");
                bench.test.commit("Mine");
            }
            team.colleague_sends("shared.txt", &lines(&[(11, "THEIRS")]));
            team.fetch().await;
            // In stage una versione e nella cartella un'altra, anche dove è arrivato qualcosa.
            bench.test.write("shared.txt", &lines(&[(2, "STAGED")]));
            bench.test.write("other.txt", &lines(&[(2, "STAGED")]));
            bench.test.git(&["add", "shared.txt", "other.txt"]);
            let work = [(2, "STAGED"), (5, "WORK")];
            bench.test.write("shared.txt", &lines(&work));
            bench.test.write("other.txt", &lines(&work));
            bench.test.write("new.txt", "WORK\n");
            let before = bench.picture();

            let case = format!("{way}, apart: {is_apart}");
            assert_eq!(team.pull(way).await, received(1), "{case}");
            let merged = [(2, "STAGED"), (5, "WORK"), (11, "THEIRS")];
            assert_eq!(bench.text("shared.txt").unwrap(), lines(&merged), "{case}");
            assert_eq!(bench.text("other.txt").unwrap(), lines(&work), "{case}");
            assert_eq!(bench.text("new.txt").unwrap(), "WORK\n", "{case}");
            let staged = bench.test.git(&["show", ":shared.txt"]) + "\n";
            assert_eq!(staged, lines(&[(2, "STAGED"), (11, "THEIRS")]), "{case}");
            let staged = bench.test.git(&["show", ":other.txt"]) + "\n";
            assert_eq!(staged, lines(&[(2, "STAGED")]), "{case}");
            assert_eq!(bench.stashes(), 0, "{case}");
            undo(bench).await;
            assert_eq!(bench.picture(), before, "{case}");
        }
    }
}

/// Meno file si toccano, meno se ne devono rimettere: chi li osserva, come un server di sviluppo, non riparte.
#[tokio::test]
async fn files_that_are_not_in_the_way_are_not_touched() {
    let team = team().await;
    let bench = &team.bench;
    let written = |name: &str| {
        let file = bench.test.work_tree().join(name);
        std::fs::metadata(file).unwrap().modified().unwrap()
    };
    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    bench.test.write("other.txt", &lines(&[(2, "WORK")]));
    bench.test.write("new.txt", "WORK\n");
    team.colleague_sends("shared.txt", &lines(&[(11, "THEIRS")]));
    let before = ["other.txt", "new.txt"].map(written);
    assert_eq!(team.pull("merge").await, received(1));
    assert_eq!(["other.txt", "new.txt"].map(written), before);
    let joined = lines(&[(2, "WORK"), (11, "THEIRS")]);
    assert_eq!(bench.text("shared.txt").unwrap(), joined);
}

/// Un collega ha tolto dei commit dal branch, e ne ha messi altri al loro posto. Un'unione li riporterebbe.
#[tokio::test]
async fn commits_withdrawn_from_the_remote_do_not_come_back() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends("mistake.txt", "SECRET\n");
    assert_eq!(team.pull("merge").await, received(1));
    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
    team.colleague
        .git(&["reset", "--quiet", "--hard", "HEAD~1"]);
    team.colleague.write("fixed.txt", "theirs\n");
    team.colleague.commit("Fixed");
    let forced = ["push", "--quiet", "--force", "origin", "main"];
    team.colleague.git(&forced);
    team.fetch().await;
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    let before = bench.picture();

    let outcome = team.pull("merge").await;
    assert_eq!(outcome["kind"], "rewritten");
    assert_eq!(outcome["withdrawn"][0]["subject"], "Change mistake.txt");
    assert_eq!(outcome["own"], 1);
    assert_eq!(bench.picture(), before);

    let mut expected = received(1);
    expected["withdrawn"] = json!(1);
    assert_eq!(team.pull("rebase").await, expected);
    assert!(bench.subjects().starts_with("Mine, Fixed, Second"));
    assert_eq!(bench.text("mistake.txt"), None);
    assert_eq!(bench.text("shared.txt").unwrap(), lines(&[(2, "WORK")]));
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// Il clone di un repository ancora vuoto.
#[tokio::test]
async fn the_first_commit_can_come_from_a_colleague() {
    let team = team().await;
    let empty = TestRepository::unborn();
    let url = team.server.url("team.git");
    empty.git(&["remote", "add", "origin", &url]);
    empty.git(&["config", "branch.main.remote", "origin"]);
    empty.git(&["config", "branch.main.merge", "refs/heads/main"]);
    empty.write("shared.txt", "MINE\n");
    let bench = Bench::new(empty).await;
    let refused = bench.try_call("pull.merge", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::FilesInTheWay));
    assert_eq!(bench.text("shared.txt").as_deref(), Some("MINE\n"));
    std::fs::remove_file(bench.test.work_tree().join("shared.txt")).unwrap();
    let outcome = bench.call("pull.merge", json!({})).await;
    assert_eq!(outcome["kind"], "done");
    assert_eq!(bench.text("shared.txt").unwrap(), lines(&[]));
}
