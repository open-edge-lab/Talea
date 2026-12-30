//! Nomi che Windows non ammette in un file.

#![cfg(windows)]

use super::{Scene, names};

/// `aux` è un dispositivo. Le versioni recenti di git, invece di lasciarlo stare, non scaricano nulla.
#[tokio::test]
async fn a_name_that_cannot_be_a_file_does_not_stop_the_others() {
    for is_pull_first in [true, false] {
        let scene = Scene::new().await;
        scene.set("main", &scene.reviewed);
        scene.set("topic", &scene.newer);
        for name in ["aux", "fix<1>", "topics/con.txt"] {
            scene.set(name, &scene.strange);
        }
        if is_pull_first {
            assert_eq!(scene.pull().await.unwrap(), "done");
            assert_eq!(scene.tip(), scene.reviewed);
        }
        for _ in 0..2 {
            scene.fetch().await;
            assert_eq!(scene.team.known(), scene.reviewed);
            assert_eq!(scene.shown().await, names([("topic", &scene.newer)]));
        }
        let expected =
            ["aux", "fix<1>", "topics/con.txt"].map(|name| format!("{name}: not allowed"));
        assert_eq!(scene.left_out().await, expected);
    }
}

/// Un byte che non è testo diventa due cifre: `release/1.<0x90>` sarebbe il file di `release/1.90`.
fn not_text() -> Vec<u8> {
    [b"refs/heads/release/1.".as_slice(), &[0x90]].concat()
}

#[tokio::test]
async fn a_name_that_is_not_text_takes_no_place() {
    let scene = Scene::new().await;
    scene.set("release/1.90", &scene.reviewed);
    scene.fetch().await;
    scene.set_raw(&not_text(), &scene.strange);
    for commit in [&scene.reviewed, &scene.newer, &scene.newer] {
        scene.set("release/1.90", commit);
        scene.fetch().await;
        assert_eq!(scene.shown().await, names([("release/1.90", commit)]));
        let place = "refs/remotes/origin/release/1.90";
        assert_eq!(scene.git(&["rev-parse", place]), *commit);
        assert_eq!(scene.left_out().await, ["release/1.\u{fffd}: not allowed"]);
    }
    scene.open("release/1.90").await;
    assert_eq!(scene.pull().await.unwrap(), "up_to_date");
    assert_eq!(scene.tip(), scene.newer);
}

/// Nemmeno quello di un branch che nel remoto non c'è, o non c'è più. Dal terminale git ce lo mette, e Talea lo toglie.
#[tokio::test]
async fn a_name_that_is_not_text_invents_nothing() {
    for was_there in [false, true] {
        let scene = Scene::new().await;
        scene.set("release/1.89", &scene.reviewed);
        if was_there {
            scene.set("release/1.90", &scene.reviewed);
        }
        scene.fetch().await;
        let before = scene.shown().await;
        scene.remove("release/1.90");
        scene.set_raw(&not_text(), &scene.strange);
        for _ in 0..2 {
            scene.fetch().await;
            assert_eq!(scene.shown().await, before);
        }
        // Dove c'era un branch resta un nome che dice il commit, e che non può sembrare quello di una versione.
        let trace = format!("release-1.90-{}", &scene.strange[..7]);
        let mut left = names([("release/1.89", &scene.reviewed)]);
        if was_there {
            left.insert(trace, scene.strange.clone());
        }
        for _ in 0..2 {
            scene.bench().terminal(&["fetch", "--quiet", "origin"]);
            scene.fetch().await;
            assert_eq!(scene.shown().await, left);
        }
    }
}
