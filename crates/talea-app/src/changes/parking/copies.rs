//! Le copie dei file che uno stash non contiene interi, mentre le modifiche tornano al loro posto.

use talea_git::SavedFiles;

use super::Parked;
use crate::changes::ChangeTurn;
use crate::changes::unregistered::keep_whole;

pub struct Copies {
    whole: SavedFiles,
    are_in_trash: bool,
}

impl Parked {
    /// Da prendere prima che le modifiche tornino.
    pub(super) fn copies(&self) -> Copies {
        Copies {
            whole: self.unregistered.clone(),
            are_in_trash: self.are_in_trash,
        }
    }
}

impl Copies {
    /// Da chiamare dopo: se le modifiche sono rimaste nello stash le copie servono nel cestino.
    pub(super) async fn settle(self, turn: &ChangeTurn, are_back: bool) {
        if !are_back && !self.are_in_trash {
            keep_whole(turn, &self.whole).await;
        }
    }
}
