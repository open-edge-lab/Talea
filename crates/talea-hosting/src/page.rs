//! Un elenco che arriva a pezzi, come lo scrivono in GraphQL tutti e due i servizi.

use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", bound = "T: DeserializeOwned")]
pub struct Page<T> {
    /// Al posto di ciò che l'account non può vedere c'è `null`.
    nodes: Option<Vec<Option<T>>>,
    #[serde(default)]
    page_info: PageInfo,
}

/// Quanti elementi ha un elenco che non serve leggere.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub total_count: u32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

impl<T> Page<T> {
    /// Con che cosa chiedere la parte successiva.
    pub fn next(&self) -> Option<String> {
        let info = &self.page_info;
        info.end_cursor.clone().filter(|_| info.has_next_page)
    }

    pub fn items(&self) -> impl Iterator<Item = &T> {
        self.nodes.iter().flatten().flatten()
    }

    pub fn into_items(self) -> impl Iterator<Item = T> {
        self.nodes.into_iter().flatten().flatten()
    }
}
