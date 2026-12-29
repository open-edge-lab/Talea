//! Quanto si legge di ciò che scrivono gli altri. GitHub e GitLab hanno i loro limiti, ma un server può essere di
//! chiunque: un titolo lunghissimo riempirebbe la memoria, e lo schermo.

use talea_core::{ChangeRequest, ChangeRequestSummary, Person, Project, RequestTarget, Reviewer};

/// Titoli e nomi: una riga.
const LONGEST_LINE: usize = 1000;

/// Descrizioni e pareri. GitHub si ferma a 65.000 caratteri, GitLab a un milione: tutto il resto è sul sito.
const LONGEST_TEXT: usize = 100_000;

/// Ciò che contiene dei testi scritti da altri.
pub(crate) trait Shorten {
    fn shorten(&mut self);
}

impl Shorten for Person {
    fn shorten(&mut self) {
        shorten(&mut self.login, LONGEST_LINE);
        if let Some(name) = &mut self.name {
            shorten(name, LONGEST_LINE);
        }
    }
}

impl Shorten for Project {
    fn shorten(&mut self) {
        shorten(&mut self.description, LONGEST_LINE);
    }
}

impl Shorten for RequestTarget {
    fn shorten(&mut self) {
        self.reviewers.iter_mut().for_each(Shorten::shorten);
    }
}

impl Shorten for ChangeRequestSummary {
    fn shorten(&mut self) {
        shorten(&mut self.title, LONGEST_LINE);
        if let Some(author) = &mut self.author {
            author.shorten();
        }
    }
}

impl Shorten for ChangeRequest {
    fn shorten(&mut self) {
        self.summary.shorten();
        shorten(&mut self.body, LONGEST_TEXT);
        for check in &mut self.checks {
            shorten(&mut check.name, LONGEST_LINE);
        }
        for review in &mut self.reviews {
            shorten(&mut review.text, LONGEST_TEXT);
            match &mut review.reviewer {
                Reviewer::Person { person } => person.shorten(),
                Reviewer::Team { name } => shorten(name, LONGEST_LINE),
            }
        }
    }
}

fn shorten(text: &mut String, longest: usize) {
    if let Some((end, _)) = text.char_indices().nth(longest) {
        text.truncate(end);
        text.push('…');
    }
}

#[cfg(test)]
mod tests {
    use talea_core::Person;

    use super::{LONGEST_LINE, Shorten};

    #[test]
    fn only_what_is_too_long_is_shortened() {
        let person = |login: &str, name: &str| Person {
            login: login.to_owned(),
            name: Some(name.to_owned()),
            picture: None,
        };
        let long = "è".repeat(LONGEST_LINE);
        let mut found = person("giulia", &format!("{long}è"));
        found.shorten();
        assert_eq!(found, person("giulia", &format!("{long}…")));
        let mut found = person("giulia", &long);
        found.shorten();
        assert_eq!(found, person("giulia", &long));
    }
}
