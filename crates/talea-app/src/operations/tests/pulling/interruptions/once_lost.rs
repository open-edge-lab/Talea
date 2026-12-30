//! I guasti da provare sempre, anche quando non si provano tutti.

use super::super::troubles::Trouble;

/// Scena, comando e guasto con cui una volta si perdeva qualcosa. `file` è uno scritto o tolto da Talea.
pub const ONCE_LOST: &[(&str, &str, Trouble)] = &[
    ("advancing", "checkout-index", Trouble::Closes),
    ("giving up a merge", "reset", Trouble::Stages),
    (
        "giving up a merge",
        "checkout-index",
        Trouble::Writes("shared.txt"),
    ),
    ("giving up a rebase", "checkout-index", Trouble::Closes),
    ("giving up a rebase", "checkout", Trouble::Closes),
    (
        "giving up a rebase",
        "checkout",
        Trouble::Writes("shared.txt"),
    ),
    (
        "skipping my commit",
        "rebase",
        Trouble::Writes("shared.txt"),
    ),
    ("skipping my commit", "rebase", Trouble::Stages),
    ("giving up the choice", "switch", Trouble::Commits),
    ("undoing", "file", Trouble::Writes("shared.txt")),
    ("onto my lines", "stash", Trouble::Stages),
    ("onto my lines", "merge-file", Trouble::Writes("shared.txt")),
    (
        "going on with a merge onto my lines",
        "merge",
        Trouble::Stages,
    ),
    ("going on with a merge", "for-each-ref", Trouble::Commits),
    (
        "going on with a merge onto my lines",
        "ls-files",
        Trouble::Commits,
    ),
    ("rebasing", "commit-tree", Trouble::Commits),
];
