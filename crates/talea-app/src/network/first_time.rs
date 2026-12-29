//! Ciò che si fa con un remoto la prima volta, per clonarlo.

use talea_core::{FirstFiles, Head, OperationError, ReferenceName, RemoteAddress, TransferPhase};
use talea_git::{
    RemoteHead, fetch_everything, read_remote_head, read_waiting_branch, write_first_files,
};

use super::NetworkTurn;

impl NetworkTurn {
    /// Da dove si comincia a lavorare in un remoto.
    pub async fn read_head_of(&self, remote: &str) -> Result<RemoteHead, OperationError> {
        let reading = read_remote_head(&self.git, self.layout(), remote, &self.network);
        self.run(reading).await
    }

    /// Scarica tutto ciò che c'è in un remoto, tag compresi.
    pub async fn fetch_everything(
        &self,
        remote: &str,
        head: &RemoteHead,
    ) -> Result<(), OperationError> {
        let main = match head {
            RemoteHead::Branch { name, .. } => Some(name),
            RemoteHead::Commit(_) | RemoteHead::Nowhere => None,
        };
        let fetching = fetch_everything(&self.git, self.layout(), remote, main, &self.network);
        self.run(fetching).await
    }

    /// Branch che un remoto vuoto propone per il primo commit.
    pub async fn read_waiting_branch(
        &self,
        address: &RemoteAddress,
    ) -> Result<Option<ReferenceName>, OperationError> {
        let asking = read_waiting_branch(&self.git, self.layout(), address, &self.network);
        self.run(asking).await
    }

    /// Scrive i file di un repository appena scaricato. La storia c'è già tutta, e resta anche se ci si ferma.
    pub async fn write_first_files(&self, head: &Head) -> Result<FirstFiles, OperationError> {
        self.show_phase(TransferPhase::WritingFiles);
        let writing = write_first_files(&self.git, self.layout(), head, &self.network);
        self.run(writing).await
    }
}
