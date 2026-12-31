//! Contenuto di un file in conflitto, diviso dove le due versioni si scontrano.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::status::{ConflictKind, ConflictSide};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ConflictContent {
    /// Ogni riga ha il suo fine riga: mettendole insieme si ha il file, carattere per carattere.
    Text {
        parts: Vec<ConflictPart>,
        encoding: TextEncoding,
        /// Quello delle righe che si aggiungono: il più usato nel file.
        line_ending: LineEnding,
        /// Vero se nella cartella il file contiene qualcosa che non ci ha messo git: salvando verrebbe sostituito.
        is_written_by_hand: bool,
        /// Da indicare salvando: se intanto è cambiato qualcosa ci si ferma.
        version: ConflictVersion,
        /// Finché è lo stesso valgono le scelte già fatte, qualunque cosa ci sia nella cartella.
        source: ConflictSource,
    },
    /// Non si sceglie riga per riga, ma una versione intera.
    Whole {
        reason: WholeReason,
        /// Che cosa ne hanno fatto le due parti, anche se è già stato risolto.
        conflict: ConflictKind,
        /// Come sopra: scegliendo verrebbe sostituito.
        is_written_by_hand: bool,
    },
}

/// Un pezzo di file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConflictPart {
    /// Uguale nelle due versioni.
    Same { lines: Vec<String> },
    /// Lo ha cambiato una parte sola, e vale il suo. `other` è come lo vede l'altra.
    Joined {
        from: ConflictSide,
        lines: Vec<String>,
        other: Vec<String>,
    },
    /// Lo hanno cambiato tutte e due, in modo diverso.
    Clash {
        ours: Vec<String>,
        theirs: Vec<String>,
        /// Com'era prima. Manca se non si sa a quale pezzo corrisponde, o se prima il file non c'era.
        base: Option<Vec<String>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub enum TextEncoding {
    #[serde(rename = "utf-8")]
    Utf8,
    /// Ciò che non è UTF-8 si legge così: ogni byte ha un carattere, e scrivendo torna identico.
    #[serde(rename = "windows-1252")]
    Windows1252,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LineEnding {
    Lf,
    CrLf,
}

/// Perché di un file in conflitto si può scegliere solo una versione intera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WholeReason {
    /// Una parte lo ha eliminato.
    Removed,
    /// Un collegamento o un submodule.
    NotAFile,
    Binary,
    TooLarge,
    /// Il file vero sta altrove (Git LFS): qui ci sono solo poche righe che lo indicano.
    Pointer,
    /// Chi ha preparato il repository non vuole che si unisca riga per riga.
    KeptWhole,
}

/// Riconosce le versioni e il file che l'utente aveva davanti.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct ConflictVersion(pub String);

/// Riconosce le versioni da cui viene un file in conflitto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct ConflictSource(pub String);
