//! Il repository come lo si vede quando qualcosa è andato storto.

use std::collections::BTreeSet;

use serde_json::Value;

use super::trial::my_words;
use crate::operations::tests::bench::Bench;

pub struct State {
    /// Contenuto dell'ultimo commit: il suo nome dipende dal momento in cui nasce.
    tree: String,
    /// Stage e file di lavoro.
    files: Vec<String>,
    /// Operazione in pausa.
    paused: Value,
    /// Modifiche che nessuno ha ancora rimesso a posto.
    left_behind: Value,
}

impl State {
    pub async fn of(bench: &Bench) -> Self {
        // Prima i riferimenti e la testa: dei primi cambiano i nomi dei commit.
        let files = bench.picture().split_off(2);
        Self {
            tree: bench.test.git(&["rev-parse", "HEAD^{tree}"]),
            files,
            paused: bench.status().await["paused"]["kind"].clone(),
            left_behind: bench.left_behind().await,
        }
    }

    /// Ciò che ho scritto io.
    pub fn words(&self) -> BTreeSet<String> {
        my_words(self.files.iter().map(String::as_str))
    }

    /// L'interfaccia mostra che c'è ancora qualcosa da fare.
    pub fn is_waiting(&self) -> bool {
        !self.paused.is_null() || !self.left_behind.is_null()
    }

    pub fn is_like(&self, other: &Self) -> bool {
        self.tree == other.tree && self.files == other.files && self.paused == other.paused
    }

    /// Ciò che manca rispetto a un altro momento, e ciò che c'è in più.
    pub fn unlike(&self, other: &Self) -> (Vec<String>, Vec<String>) {
        let without = |from: &Self, to: &Self| {
            let lines = from.files.iter().filter(|line| !to.files.contains(line));
            lines.map(|line| line.chars().take(160).collect()).collect()
        };
        (without(other, self), without(self, other))
    }
}
