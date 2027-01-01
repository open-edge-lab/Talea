//! Dove due contenuti sono diversi, secondo git.

use std::ops::Range;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::Git;
use crate::version_merge::QUICK_ENOUGH;

const COMMAND: &str = "diff";

/// Come quando git unisce due versioni, qualunque cosa dica la configurazione.
const OPTIONS: &[&str] = &[
    "--unified=0",
    // Se no due cambiamenti vicini sembrerebbero uno solo, con in mezzo delle righe uguali.
    "--inter-hunk-context=0",
    "--no-indent-heuristic",
    // Che cosa sia un testo lo decide già chi chiama.
    "--text",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
];

/// Righe cambiate fra un contenuto e un altro, contate da zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub before: Range<usize>,
    pub after: Range<usize>,
}

/// Che cosa risponde git confrontando due contenuti. Per chiederglielo basta sapere quali sono, per capire la risposta
/// bisogna averli letti. Vuota se sono lo stesso.
#[derive(Debug)]
pub struct Comparison(Vec<u8>);

pub async fn compare(
    git: &Git,
    repository: &RepositoryLayout,
    before: ObjectId,
    after: ObjectId,
) -> Result<Comparison, GitError> {
    if before == after {
        return Ok(Comparison(Vec::new()));
    }
    let compare = |algorithm: &str| {
        let objects = [before, after].map(|object| object.to_string());
        let arguments = OPTIONS.iter().map(|option| (*option).to_owned());
        let arguments = arguments.chain([format!("--diff-algorithm={algorithm}")]);
        let arguments = arguments.chain(objects).chain(["--".to_owned()]);
        git.reading(repository, COMMAND, arguments)
            .of_real_objects()
    };
    let output = match compare("histogram").within(QUICK_ENOUGH).output().await {
        Err(GitError::TimedOut { .. }) => compare("myers").output().await?,
        output => output?,
    };
    Ok(Comparison(output))
}

impl Comparison {
    /// I cambiamenti dal primo contenuto al secondo, che hanno queste righe. Sono in ordine, e fra uno e il seguente c'è
    /// sempre almeno una riga uguale.
    pub fn changes(&self, before: usize, after: usize) -> Result<Vec<Change>, GitError> {
        parse(&self.0, before, after).ok_or_else(|| GitError::InvalidOutput {
            command: COMMAND,
            reason: "the changes do not match the files".to_owned(),
        })
    }
}

/// Niente se le intestazioni non stanno insieme, o non stanno nei file.
fn parse(output: &[u8], before: usize, after: usize) -> Option<Vec<Change>> {
    let lines = output.split(|byte| *byte == b'\n');
    // Le righe dei file cominciano sempre con un segno.
    let headers = lines.filter(|line| line.starts_with(b"@@ "));
    let changes: Vec<_> = headers.map(parse_header).collect::<Option<_>>()?;
    let (mut old, mut new) = (0, 0);
    for change in &changes {
        // Ciò che sta in mezzo è uguale: è lungo lo stesso.
        let is_next = change.before.start >= old && change.after.start >= new;
        if !is_next || change.before.start - old != change.after.start - new {
            return None;
        }
        (old, new) = (change.before.end, change.after.end);
    }
    (old <= before && new <= after && before - old == after - new).then_some(changes)
}

/// `@@ -12,3 +14,0 @@`, e a volte altro.
fn parse_header(line: &[u8]) -> Option<Change> {
    let line = String::from_utf8_lossy(line);
    let (ranges, _) = line.strip_prefix("@@ -")?.split_once(" @@")?;
    let (before, after) = ranges.split_once(" +")?;
    Some(Change {
        before: parse_range(before)?,
        after: parse_range(after)?,
    })
}

/// `12,3` sono tre righe a partire dalla dodicesima, `12` una sola. Quando non ce n'è nessuna, il numero è quello della
/// riga che viene prima.
fn parse_range(text: &str) -> Option<Range<usize>> {
    let (start, count) = text.split_once(',').unwrap_or((text, "1"));
    let (start, count) = (start.parse::<usize>().ok()?, count.parse::<usize>().ok()?);
    let start = if count == 0 {
        start
    } else {
        start.checked_sub(1)?
    };
    Some(start..start.checked_add(count)?)
}

#[cfg(test)]
mod tests {
    use super::{Change, parse};

    #[test]
    fn headers_say_which_lines_have_changed() {
        let output = b"diff --git a/1 b/2\n--- a/1\n+++ b/2\n@@ -2 +2,2 @@ fn main() {\n-b\n+B\n+B\n@@ -4,0 +6 @@\n+@@ -9 +9 @@\n@@ -6,2 +7,0 @@\n-x\n-y\n\\ No newline at end of file\n";
        let expected = [
            Change {
                before: 1..2,
                after: 1..3,
            },
            Change {
                before: 4..4,
                after: 5..6,
            },
            Change {
                before: 5..7,
                after: 7..7,
            },
        ];
        assert_eq!(parse(output, 7, 7).unwrap(), expected);
        assert_eq!(parse(b"", 3, 3).unwrap(), []);
    }

    #[test]
    fn headers_that_do_not_match_the_files_are_refused() {
        for (output, before, after) in [
            ("@@ -2 +2 @@\n", 1, 1),
            ("@@ -2 +3 @@\n", 5, 5),
            ("@@ -2 +2 @@\n", 5, 6),
            ("@@ -4 +4 @@\n@@ -2 +2 @@\n", 5, 5),
            ("@@ -0 +1 @@\n", 5, 5),
            ("@@ -x +1 @@\n", 5, 5),
            ("@@ -1,18446744073709551615 +1 @@\n", 5, 5),
        ] {
            assert_eq!(parse(output.as_bytes(), before, after), None, "{output}");
        }
    }
}
