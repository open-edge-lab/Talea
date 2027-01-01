//! Un file in cui git mostra insieme le versioni di un conflitto, separate da segni.

/// I segni sono lunghi almeno così. Di più se lo chiede un attributo del file.
const SHORTEST_MARKER: usize = 7;

/// Ciò che si legge tenendo sempre la stessa versione. Due scontri vicini possono comparire come uno solo: dipende da
/// chi li ha scritti, ma ciò che si legge così è lo stesso.
///
/// I nomi accanto ai segni non contano, perché cambiano se il conflitto è stato riaperto, e nemmeno come le righe vanno
/// a capo.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ShownVersions<'a> {
    ours: Vec<&'a [u8]>,
    /// Quella di partenza. Vuota se git non la mostra.
    base: Vec<&'a [u8]>,
    theirs: Vec<&'a [u8]>,
    has_base: bool,
}

/// A chi appartengono le righe che seguono un segno.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Everyone,
    Ours,
    Base,
    Theirs,
}

impl<'a> ShownVersions<'a> {
    /// Niente se i segni mancano, o se non sono come li scrive git.
    pub fn read(content: &'a [u8]) -> Option<Self> {
        let mut shown = Self::default();
        let (mut place, mut length, mut clashes) = (Place::Everyone, 0, 0);
        for line in unended_lines(content) {
            let is_marker = |sign: u8| marker_length(line, sign) == Some(length);
            place = match place {
                Place::Everyone => {
                    if let Some(found) = marker_length(line, b'<') {
                        length = found;
                        clashes += 1;
                        Place::Ours
                    } else {
                        shown.add(place, line);
                        place
                    }
                }
                Place::Ours if is_marker(b'|') => {
                    // O la si vede sempre, o mai.
                    if clashes > 1 && !shown.has_base {
                        return None;
                    }
                    shown.has_base = true;
                    Place::Base
                }
                Place::Ours if is_marker(b'=') && shown.has_base => return None,
                Place::Ours | Place::Base if is_marker(b'=') => Place::Theirs,
                Place::Theirs if is_marker(b'>') => Place::Everyone,
                Place::Ours | Place::Base | Place::Theirs => {
                    shown.add(place, line);
                    place
                }
            };
        }
        if !shown.has_base {
            // Dipende da come sono raggruppati gli scontri, e non la vede nessuno.
            shown.base.clear();
        }
        (clashes > 0 && place == Place::Everyone).then_some(shown)
    }

    /// Vero se, tenendo sempre la stessa versione, si leggono questi due testi: allora non contiene altro. Se mostra
    /// anche quella di partenza non lo dice, perché può averla cambiata l'utente.
    pub fn are(&self, ours: &[u8], theirs: &[u8]) -> bool {
        let is_same = |shown: &[&[u8]], text| shown.iter().copied().eq(unended_lines(text));
        !self.has_base && is_same(&self.ours, ours) && is_same(&self.theirs, theirs)
    }

    fn add(&mut self, place: Place, line: &'a [u8]) {
        let versions = [
            (Place::Ours, &mut self.ours),
            (Place::Base, &mut self.base),
            (Place::Theirs, &mut self.theirs),
        ];
        for (whose, lines) in versions {
            if place == whose || place == Place::Everyone {
                lines.push(line);
            }
        }
    }
}

/// Le righe di un testo, senza guardare come vanno a capo.
pub fn unended_lines(content: &[u8]) -> impl Iterator<Item = &[u8]> {
    let lines = content.split(|byte| *byte == b'\n');
    lines.map(|line| line.strip_suffix(b"\r").unwrap_or(line))
}

/// Quanto è lungo il segno con cui comincia una riga. Niente se non è un segno: dopo può esserci solo un nome.
pub fn marker_length(line: &[u8], sign: u8) -> Option<usize> {
    let length = line.iter().take_while(|byte| **byte == sign).count();
    let is_marker = length >= SHORTEST_MARKER
        && line
            .get(length)
            .is_none_or(|byte| sign != b'=' && *byte == b' ');
    is_marker.then_some(length)
}

#[cfg(test)]
mod tests {
    use super::ShownVersions;

    const WRITTEN: &[u8] = b"a\n<<<<<<< HEAD\nmine\n=======\ntheirs\n>>>>>>> topic\nb\n";

    fn are_same(one: &[u8], other: &[u8]) -> bool {
        let one = ShownVersions::read(one);
        one.is_some() && one == ShownVersions::read(other)
    }

    #[test]
    fn only_what_the_user_wrote_makes_a_difference() {
        let reopened = b"a\r\n<<<<<<< ours\r\nmine\r\n=======\r\ntheirs\r\n>>>>>>> theirs\r\nb\r\n";
        assert!(are_same(WRITTEN, reopened));
        let longer = b"a\n<<<<<<<<< x\nmine\n=========\ntheirs\n>>>>>>>>> y\nb\n";
        assert!(are_same(WRITTEN, longer), "an attribute asks for it");
        for edited in [
            &b"a\n<<<<<<< HEAD\nmine\n=======\nboth\n>>>>>>> topic\nb\n"[..],
            b"a\n<<<<<<< HEAD\nmine\n=======\ntheirs\n>>>>>>> topic\n",
            b"a\n<<<<<<< HEAD\nmine\n======= note\ntheirs\n>>>>>>> topic\nb\n",
            b"a\nmine\nb\n",
            b"a\n<<<<<<< HEAD\nmine\n",
        ] {
            assert!(!are_same(WRITTEN, edited));
        }
        // Una riga del testo che comincia come un segno, ma non lo è.
        let text = |last: &str| [WRITTEN, b"<<<<<<<", last.as_bytes(), b"\n"].concat();
        assert!(are_same(&text("x"), &text("x")));
        assert!(!are_same(&text("x"), &text("y")));
    }

    /// `git merge` e `git merge-file` non sono d'accordo su quando due scontri sono abbastanza vicini da farne uno.
    #[test]
    fn close_clashes_can_be_shown_together() {
        let apart =
            b"<<<<<<< a\n1\n=======\n2\n>>>>>>> b\n}\n<<<<<<< a\n3\n=======\n4\n>>>>>>> b\n";
        let together = b"<<<<<<< a\n1\n}\n3\n=======\n2\n}\n4\n>>>>>>> b\n";
        assert!(are_same(apart, together));
        let half_resolved = b"1\n}\n<<<<<<< a\n3\n=======\n4\n>>>>>>> b\n";
        assert!(!are_same(apart, half_resolved));
    }

    #[test]
    fn nothing_but_the_two_versions_is_shown() {
        let are = |content, ours: &[u8], theirs: &[u8]| {
            ShownVersions::read(content).unwrap().are(ours, theirs)
        };
        assert!(are(WRITTEN, b"a\nmine\nb\n", b"a\r\ntheirs\r\nb\r\n"));
        assert!(!are(WRITTEN, b"a\nmine\nb\n", b"a\nmine\nb\n"));
        assert!(!are(WRITTEN, b"a\nmine\n", b"a\ntheirs\n"));
        let with_base = b"<<<<<<< a\n1\n||||||| b\n0\n=======\n2\n>>>>>>> c\n";
        assert!(!are(with_base, b"1\n", b"2\n"), "the first one is unknown");
    }

    #[test]
    fn the_first_version_counts_if_it_is_shown() {
        let shown = |base: &str| {
            let text = format!("<<<<<<< a\n1\n||||||| b\n{base}\n=======\n2\n>>>>>>> c\n");
            text.into_bytes()
        };
        assert!(are_same(&shown("0"), &shown("0")));
        assert!(!are_same(&shown("0"), &shown("edited")));
        let without = b"<<<<<<< a\n1\n=======\n2\n>>>>>>> c\n";
        assert!(!are_same(&shown("0"), without));
        assert_eq!(
            ShownVersions::read(&[&shown("0")[..], without].concat()),
            None
        );
        assert_eq!(
            ShownVersions::read(&[without, &shown("0")[..]].concat()),
            None
        );
    }
}
