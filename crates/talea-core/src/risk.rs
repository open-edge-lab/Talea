//! Livello di rischio di un'operazione.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Decide le conferme nell'interfaccia e i permessi concessi agli LLM esterni.
///
/// L'ordine conta: un livello di accesso ammette le operazioni con rischio minore o uguale.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    /// Non cambia nulla.
    Read,
    /// Modifica locale recuperabile.
    LocalWrite,
    /// Ha effetti fuori dal PC.
    Remote,
    /// Può far perdere lavoro.
    Destructive,
}

#[cfg(test)]
mod tests {
    use super::Risk;

    #[test]
    fn risk_levels_are_ordered_from_harmless_to_dangerous() {
        assert!(Risk::Read < Risk::LocalWrite);
        assert!(Risk::LocalWrite < Risk::Remote);
        assert!(Risk::Remote < Risk::Destructive);
    }
}
