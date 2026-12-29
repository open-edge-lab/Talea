//! Le copie dei file che uno stash non contiene interi, mentre le modifiche tornano al loro posto.

use talea_git::SavedFiles;

use super::Parked;
use crate::changes::ChangeTurn;
use crate::changes::unregistered::{forget_those_back, keep_whole};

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
    /// Da chiamare dopo. Se le modifiche sono rimaste nello stash le copie servono nel cestino. Se sono tornate,
    /// l'utente deve sapere solo dei file a cui manca qualcosa.
    pub(super) async fn settle(self, turn: &ChangeTurn, are_back: bool) {
        match (are_back, self.are_in_trash) {
            (true, true) => forget_those_back(turn, &self.whole).await,
            (false, false) => keep_whole(turn, &self.whole).await,
            _ => {}
        }
    }
}
