//! `picture.read`: l'immagine di una persona.
//!
//! Chi la chiede ha solo un'impronta: da dove scaricarla lo sa il motore, e solo per quelle che un servizio ha nominato.

use data_encoding::BASE64;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{OperationError, PictureId, PictureKind, Risk};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PictureReadInput {
    pub picture: PictureId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReadPicture {
    pub kind: PictureKind,
    /// In base64.
    pub content: String,
}

impl Operation for PictureReadInput {
    const NAME: &'static str = "picture.read";
    const RISK: Risk = Risk::Read;

    type Output = ReadPicture;

    async fn run(self, state: &AppState) -> Result<ReadPicture, OperationError> {
        let picture = state.accounts().picture(&self.picture).await?;
        Ok(ReadPicture {
            kind: picture.kind,
            content: BASE64.encode(&picture.content),
        })
    }
}
