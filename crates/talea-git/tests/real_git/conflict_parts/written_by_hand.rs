//! Ciò che ha scritto l'utente in un file in conflitto si riconosce da ciò che ci ha messo git.

use talea_testkit::TestRepository;

use super::{Clash, NAME, Workshop};

/// Un'unione ferma in conflitto: `file.txt` com'era prima, com'è in questo branch e nell'altro.
fn merging([base, ours, theirs]: [&str; 3]) -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["config", "core.autocrlf", "true"]);
    test.git(&["config", "core.safecrlf", "false"]);
    test.write(NAME, base);
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write(NAME, theirs);
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write(NAME, ours);
    test.commit("Main");
    test
}

/// Il conflitto come lo mostra git, con uno dei suoi stili.
async fn shown_as(test: &TestRepository, style: &str) -> Clash {
    test.git(&["config", "merge.conflictStyle", style]);
    test.git(&["reset", "--quiet", "--hard"]);
    test.git_expecting_failure(&["merge", "topic"]);
    Clash {
        workshop: Workshop::new(test.duplicate()).await,
    }
}

/// Ciò che ha scritto l'utente si riconosce da ciò che ci ha messo git, comunque sia arrivato il conflitto.
#[tokio::test]
async fn what_the_user_wrote_is_told_apart() {
    let content = |middle: &str, end: &str| format!("1\n2\n{middle}\n4\n5\n6\n{end}\n");
    let versions = [("3", "7"), ("main", "main 7"), ("topic", "7")];
    let versions = versions.map(|(middle, end)| content(middle, end));
    let test = merging(versions.each_ref().map(String::as_str));
    for style in ["merge", "diff3"] {
        let clash = shown_as(&test, style).await;
        let test = &clash.workshop.test;
        assert!(
            !clash.is_written_by_hand().await,
            "{style}, as git wrote it"
        );
        let shown = test.read(NAME).unwrap();
        std::fs::write(
            test.work_tree().join(NAME),
            [&shown[..], b"mine\n"].concat(),
        )
        .unwrap();
        assert!(clash.is_written_by_hand().await, "{style}, with my line");
        for known in [content("main", "main 7"), content("topic", "main 7")] {
            test.write(NAME, &known);
            assert!(!clash.is_written_by_hand().await, "{style}, {known}");
        }
        std::fs::remove_file(test.work_tree().join(NAME)).unwrap();
        assert!(!clash.is_written_by_hand().await, "{style}, no file");
    }
}

/// Fra i due scontri ci sono solo parentesi: `git merge` li tiene separati, `git merge-file` ne fa uno.
#[tokio::test]
async fn close_clashes_are_not_the_work_of_the_user() {
    let versions = ["base", "ours", "theirs"].map(|who| {
        let closing = "      }\n    }\n  }\n}\n\n";
        format!("start\n  {who} one();\n{closing}  {who} two();\n}}\n")
    });
    let test = merging(versions.each_ref().map(String::as_str));
    for style in ["merge", "diff3"] {
        let clash = shown_as(&test, style).await;
        let test = &clash.workshop.test;
        let shown = String::from_utf8(test.read(NAME).unwrap()).unwrap();
        assert_eq!(shown.matches("<<<<<<< ").count(), 2, "{style}");
        assert!(!clash.is_written_by_hand().await, "{style}");
        // Il primo è già risolto.
        let (_, rest) = shown.split_once(">>>>>>> topic\r\n").unwrap();
        test.write(NAME, &format!("start\r\n  ours one();\r\n{rest}"));
        assert!(clash.is_written_by_hand().await, "{style}, half way");
    }
}

/// Un testo già in stage conta anche se nella cartella adesso c'è una delle versioni.
#[tokio::test]
async fn what_is_only_in_the_stage_counts_too() {
    let test = merging(["base\n", "ours\n", "theirs\n"]);
    let clash = shown_as(&test, "merge").await;
    let test = &clash.workshop.test;
    let staged = [("both\n", true), ("theirs\n", false)];
    for (staged, is_by_hand) in staged {
        test.write(NAME, staged);
        test.git(&["add", NAME]);
        test.write(NAME, "ours\n");
        assert_eq!(clash.is_written_by_hand().await, is_by_hand, "{staged}");
    }
}
