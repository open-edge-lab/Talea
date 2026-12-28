//! Ricevere ciò che hanno inviato gli altri.

/// Come unire ciò che si riceve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullWay {
    /// Se si è andati avanti entrambi nasce un commit di unione.
    Merge,
    /// I propri commit vengono riapplicati dopo quelli ricevuti.
    Rebase,
    /// Solo se al branch basta avanzare.
    FastForward,
}
