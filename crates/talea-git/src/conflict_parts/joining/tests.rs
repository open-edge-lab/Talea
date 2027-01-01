use super::{Changes, Piece, TOO_FEW, Texts, can_be_divided, join};
use crate::conflict_parts::changes::Change;

/// Un repository preparato apposta può contenere migliaia di scontri.
#[test]
fn thousands_of_clashes_are_split_at_once() {
    const COUNT: usize = 50_000;
    let ours: Vec<&[u8]> = (0..COUNT * 2).map(|index| choose(index, b"ours")).collect();
    let theirs: Vec<&[u8]> = (0..COUNT * 2)
        .map(|index| choose(index, b"theirs"))
        .collect();
    let changes: Vec<_> = (0..COUNT)
        .map(|index| Change {
            before: index * 2..index * 2 + 1,
            after: index * 2..index * 2 + 1,
        })
        .collect();
    let texts = Texts {
        ours: &ours,
        theirs: &theirs,
        base: Some(COUNT * 2),
    };
    let changes = Changes {
        ours: changes.clone(),
        theirs: changes.clone(),
        between: Some(changes),
    };
    let pieces = join(texts, &changes);
    let is_clash = |piece: &&Piece| matches!(piece, Piece::Clash { .. });
    assert_eq!(pieces.iter().filter(is_clash).count(), COUNT);
}

/// Quante righe uguali ci sono in mezzo decide se serve anche il confronto fra le due versioni.
#[test]
fn a_clash_is_compared_again_only_if_it_can_be_divided() {
    for count in 0..TOO_FEW + 3 {
        let shared = (0..count).map(|_| &b"shared"[..]);
        let ours = [&b"a"[..]]
            .into_iter()
            .chain(shared.clone())
            .chain([&b"b"[..]]);
        let ours = ours.collect::<Vec<_>>();
        let theirs = [&b"c"[..], b"d"]
            .into_iter()
            .chain(shared)
            .chain([&b"e"[..]]);
        let theirs = theirs.collect::<Vec<_>>();
        let texts = Texts {
            ours: &ours,
            theirs: &theirs,
            base: Some(1),
        };
        let all_of = |lines: &[&[u8]]| {
            vec![Change {
                before: 0..1,
                after: 0..lines.len(),
            }]
        };
        let mut changes = Changes {
            ours: all_of(&ours),
            theirs: all_of(&theirs),
            between: None,
        };
        let whole = join(texts, &changes);
        assert_eq!(can_be_divided(texts, &whole), count > TOO_FEW, "{count}");
        changes.between = Some(vec![
            Change {
                before: 0..1,
                after: 0..2,
            },
            Change {
                before: count + 1..count + 2,
                after: count + 2..count + 3,
            },
        ]);
        let divided = join(texts, &changes);
        assert_eq!(divided == whole, count <= TOO_FEW, "{count}");
    }
}

fn choose(index: usize, changed: &'static [u8]) -> &'static [u8] {
    if index.is_multiple_of(2) {
        changed
    } else {
        b"same"
    }
}
