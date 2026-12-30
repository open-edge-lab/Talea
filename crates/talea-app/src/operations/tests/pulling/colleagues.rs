//! Due colleghi sullo stesso branch, a caso: ognuno scrive, mette in stage, crea commit, riceve, invia e a volte ci
//! ripensa. Ogni riga che scrivono è unica, e nessuno cancella mai ciò che ha scritto qualcuno: se una riga sparisce,
//! l'ha persa Talea.

mod apart;
mod checks;
mod exchanging;
mod person;
mod rarely;
mod stashing;

use std::env;
use std::time::Duration;

use talea_testkit::TestRepository;
use tokio::time::timeout;

use self::checks::PEOPLE;
use self::person::{FILES, FIRST_FILES, Person};
use super::chance::Dice;
use super::many::{Case, try_out};

/// Meno di quanto può durare un caso qualunque: così si sa anche che cosa stava facendo.
const LONGEST: Duration = Duration::from_mins(12);

/// Partono dagli stessi file, e si scambiano i commit attraverso una cartella.
async fn meet() -> [Person; 2] {
    let first = TestRepository::with_commit();
    for name in FILES.iter().take(FIRST_FILES) {
        let lines = (1..=14).map(|number| format!("line {number} of {name}\n"));
        first.write(name, &lines.collect::<String>());
    }
    first.commit("Base");
    first.git(&["clone", "--quiet", "--bare", ".", "../team.git"]);
    let place = first.parent().join("team.git");
    let place = place.to_str().unwrap().to_owned();
    first.git(&["remote", "add", "origin", &place]);
    first.git(&["fetch", "--quiet", "origin"]);
    first.git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
    let second = TestRepository::unborn();
    second.git(&["remote", "add", "origin", &place]);
    second.git(&["fetch", "--quiet", "origin"]);
    second.git(&["switch", "--quiet", "main"]);
    let [one, other] = PEOPLE;
    [
        Person::new(one, first).await,
        Person::new(other, second).await,
    ]
}

/// Con `TELL` tutta la storia, e non solo la fine.
fn tell_all(told: &[String]) {
    if env::var_os("TELL").is_some() {
        println!("TELL {}", told.join("\nTELL "));
    }
}

struct Story {
    seed: u64,
    steps: usize,
    /// Con tutto ciò che succede meno spesso. Senza, una storia già vista resta identica.
    is_wide: bool,
}

impl Story {
    /// Racconta ciò che è successo fino al primo problema.
    async fn live(&self, told: &mut Vec<String>) -> Result<(), String> {
        let mut dice = Dice(self.seed);
        let mut people = meet().await;
        if self.is_wide {
            for person in &mut people {
                person.surprises = Some(Dice(self.seed));
            }
        }
        for _ in 0..self.steps {
            let person = &mut people[dice.roll(2)];
            let action = if self.is_wide && dice.is_lucky(25) {
                person.act_rarely(&mut dice).await
            } else {
                person.act(&mut dice).await
            };
            told.push(format!("{} {action:?}", person.name));
            action?;
            if self.is_wide {
                person.come_back().await?;
            }
            let problems = person.look();
            if !problems.is_empty() {
                return Err(problems.join("; "));
            }
        }
        // Alla fine si scambiano tutto: devono avere lo stesso, e non deve mancare nulla.
        for turn in 0..6 {
            let person = &mut people[turn % 2];
            while person.bench.stashes() > 0 {
                let back = person.stash().await;
                told.push(format!("{} at the end {back:?}", person.name));
                back?;
            }
            person.commit().await?;
            person.commit().await?;
            let mut always = Dice(u64::MAX / 3);
            if !person.unmerged().is_empty() {
                let back = person.bring_everything_back(&mut always).await;
                told.push(format!("{} at the end {back:?}", person.name));
                back?;
            }
            let mut outcome = person.pull(&mut always).await?;
            for _ in 0..8 {
                if !outcome.contains("then back") {
                    break;
                }
                outcome = person.pull(&mut always).await?;
            }
            told.push(format!("{} at the end {outcome}", person.name));
            let pushed = person.push(&mut always).await?;
            told.push(format!("{} at the end {pushed}", person.name));
            let problems = person.look();
            if !problems.is_empty() {
                return Err(format!("at the end {}", problems.join("; ")));
            }
        }
        let [first, second] = &people;
        let everything = &first.written | &second.written;
        for person in &people {
            let missing = &everything - &person.registered("HEAD");
            if !missing.is_empty() {
                return Err(format!("{} never got {missing:?}", person.name));
            }
        }
        let tree = |person: &Person| person.bench.test.git(&["rev-parse", "HEAD^{tree}"]);
        if tree(first) != tree(second) {
            return Err("they do not have the same files".to_owned());
        }
        Ok(())
    }
}

impl Case for Story {
    fn name(&self) -> String {
        let kind = if self.is_wide { "wide " } else { "" };
        format!("{kind}seed {}", self.seed)
    }

    async fn run(&self) -> Vec<String> {
        let mut told = Vec::new();
        let lived = timeout(LONGEST, self.live(&mut told)).await;
        match lived.unwrap_or_else(|_| Err("it never ends".to_owned())) {
            Ok(()) => Vec::new(),
            Err(problem) => {
                tell_all(&told);
                let last = told.len().saturating_sub(12);
                vec![format!("{problem} || {}", told[last..].join(" | "))]
            }
        }
    }
}

#[test]
fn some_days_of_two_colleagues() {
    let stories = (1..=4).map(|seed| Story {
        seed,
        steps: 12,
        is_wide: seed > 2,
    });
    try_out(stories.collect(), 2);
}

/// `FROM` è il primo seme, `COUNT` quanti, `STEPS` quanto dura ogni storia. Con `WIDE` succede anche ciò che è meno
/// frequente.
#[test]
#[ignore = "hundreds of stories take minutes: before a release"]
fn many_days_of_two_colleagues() {
    let number = |name: &str, usual: u64| {
        let given = env::var(name).ok().and_then(|text| text.parse().ok());
        given.unwrap_or(usual)
    };
    let (from, count) = (number("FROM", 1000), number("COUNT", 400));
    let steps = usize::try_from(number("STEPS", 40)).unwrap();
    let together = usize::try_from(number("TOGETHER", 4)).unwrap();
    let is_wide = env::var_os("WIDE").is_some();
    let stories = (from..from + count).map(|seed| Story {
        seed,
        steps,
        is_wide,
    });
    try_out(stories.collect(), together);
}
