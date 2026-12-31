//! Qualcosa va storto mentre si scrive un testo composto: a ogni passo c'è il file di prima, o quello nuovo per intero.

use talea_git::faults::{Fault, Faults, Step};

use super::{BOTH, Bench, NAME, merging, read, with_conflict, writing};

const STEPS: [Step; 3] = [Step::Reading, Step::Changing, Step::Writing];

/// Prima di scrivere il file contiene ciò che ha scritto l'utente.
async fn corrected_by_hand() -> Bench {
    let bench = merging(with_conflict()).await;
    bench.test.write(NAME, "by hand\n");
    bench
}

/// Quanti passi di ogni genere servono.
async fn count_steps() -> Vec<(Step, usize)> {
    let bench = corrected_by_hand().await;
    let faults = Faults::default();
    let input = writing(&read(&bench).await, BOTH);
    let written = faults.during(bench.try_call("conflict.write", input)).await;
    assert!(written.unwrap().is_ok());
    let count = |step| (step, faults.reached(step).len());
    STEPS.map(count).into()
}

/// Un guasto a ogni passo. `check` guarda che cosa resta.
async fn at_every_step(fault: impl Fn(&Bench) -> Fault, check: impl AsyncFn(Bench, String)) {
    for (step, count) in count_steps().await {
        for position in 0..count {
            let bench = corrected_by_hand().await;
            let input = writing(&read(&bench).await, BOTH);
            let faults = Faults::at(step, position, fault(&bench));
            let outcome = faults.during(bench.try_call("conflict.write", input)).await;
            let context = format!("{step:?} {position}: {outcome:?}");
            let bench = if outcome.is_none() {
                bench.restarted().await
            } else {
                bench
            };
            check(bench, context).await;
        }
    }
}

#[tokio::test]
async fn a_failure_leaves_the_file_of_before() {
    at_every_step(
        |_| Fault::Fail,
        async |bench, context| {
            let text = bench.text(NAME);
            // Se non riesce solo ciò che viene dopo, il file c'è già.
            assert!(
                matches!(text.as_deref(), Some("by hand\n" | BOTH)),
                "{context}: {text:?}"
            );
            let is_open = bench.status().await["conflicted"].as_array().unwrap().len() == 1;
            assert_eq!(is_open, text.as_deref() == Some("by hand\n"), "{context}");
        },
    )
    .await;
}

#[tokio::test]
async fn closing_talea_loses_nothing() {
    at_every_step(
        |_| Fault::Close,
        async |bench, context| {
            // Chi riapre Talea guarda lo stato, e ciò che era stato spostato torna.
            bench.status().await;
            let text = bench.text(NAME);
            assert!(
                matches!(text.as_deref(), Some("by hand\n" | BOTH)),
                "{context}: {text:?}"
            );
        },
    )
    .await;
}

/// Un editor aperto a fianco salva proprio in quel momento.
#[tokio::test]
async fn a_file_saved_right_then_stays() {
    const NEWEST: &str = "typed just now\n";
    at_every_step(
        |bench| {
            let file = bench.test.work_tree().join(NAME);
            Fault::Meanwhile(Box::new(move || std::fs::write(file, NEWEST).unwrap()))
        },
        async |bench, context| {
            let kept = [bench.text(NAME).unwrap_or_default(), bench.trashed()];
            assert!(kept[0] == NEWEST, "{context}: {kept:?}");
        },
    )
    .await;
}
