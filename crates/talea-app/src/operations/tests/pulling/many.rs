//! Molti casi provati insieme, per sapere di tutti che cosa non va e non solo del primo.

use std::env;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use tokio::runtime::Runtime;

pub trait Case: Send {
    fn name(&self) -> String;

    /// Ciò che non va, se c'è.
    fn run(&self) -> impl Future<Output = Vec<String>>;
}

/// Prova dei casi, alcuni insieme, e racconta che cosa non va.
pub fn try_out<C: Case>(cases: Vec<C>, together: usize) {
    let count = cases.len();
    let queue = Mutex::new(cases);
    let problems = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..together {
            scope.spawn(|| {
                let runtime = Runtime::new().unwrap();
                loop {
                    let Some(case) = queue.lock().unwrap().pop() else {
                        break;
                    };
                    let run = AssertUnwindSafe(|| runtime.block_on(case.run()));
                    let failed = |_| vec!["the test itself failed".to_owned()];
                    let found = catch_unwind(run).unwrap_or_else(failed);
                    let name = case.name();
                    let named = found.iter().map(|problem| format!("{name}: {problem}"));
                    problems.lock().unwrap().extend(named);
                }
            });
        }
    });
    let mut problems = problems.into_inner().unwrap();
    problems.sort();
    for problem in &problems {
        println!("REPORT {problem}");
    }
    let found = problems.len();
    println!("TRIED {count} cases, {found} problems");
    assert_eq!(found, 0, "problems in {count} cases");
}

/// Con `PART=0/4` solo un quarto, con `ONLY` quelli che contengono quel testo nel nome, `TOGETHER` alla volta.
pub fn try_out_everything<C: Case>(cases: Vec<C>) {
    let part = env::var("PART").unwrap_or_else(|_| "0/1".to_owned());
    let (index, parts) = part.split_once('/').unwrap();
    let (index, parts): (usize, usize) = (index.parse().unwrap(), parts.parse().unwrap());
    let only = env::var("ONLY").unwrap_or_default();
    let together = env::var("TOGETHER").map_or(4, |number| number.parse().unwrap());
    let cases = cases.into_iter().filter(|case| case.name().contains(&only));
    try_out(cases.skip(index).step_by(parts).collect(), together);
}
