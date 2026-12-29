//! Le immagini delle persone: da dove si possono scaricare, e con che nome le conosce l'interfaccia.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use sha2::{Digest, Sha256};
use talea_core::{HostingService, PictureId};

use crate::site::HostingSite;

/// Lato in pixel: il doppio di quanto si vede, per gli schermi più fitti.
pub(crate) const SIZE: u32 = 64;

/// Quante se ne ricordano. Oltre si ricomincia: chi serve ancora torna con l'elenco successivo.
const MOST: usize = 4096;

/// Indirizzi delle immagini incontrate finora.
///
/// Un'interfaccia chiede un'immagine per nome, e può avere solo quelle che un servizio ha già nominato.
#[derive(Debug, Default)]
pub struct Pictures(Mutex<HashMap<PictureId, String>>);

impl Pictures {
    /// Dà un nome a un'immagine. Niente se non sta su un server del servizio: un altro, come Gravatar, saprebbe quali
    /// persone incontra l'utente.
    pub(crate) fn recognize(&self, site: &HostingSite, address: &str) -> Option<PictureId> {
        let address = own_address(site, address)?;
        let id = Sha256::digest(address.as_bytes())
            .iter()
            .take(16)
            .fold(String::new(), |id, byte| format!("{id}{byte:02x}"));
        let id = PictureId(id);
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if known.len() >= MOST {
            known.clear();
        }
        known.insert(id.clone(), address);
        Some(id)
    }

    /// Da dove si scarica.
    pub fn address_of(&self, id: &PictureId) -> Option<String> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(id).cloned()
    }
}

fn own_address(site: &HostingSite, address: &str) -> Option<String> {
    if address.contains(|letter: char| letter.is_control() || letter.is_whitespace()) {
        return None;
    }
    let server = &site.server;
    let origin = format!("{}://{}", server.protocol(), server.host());
    // GitLab scrive le sue senza il server, da cui iniziano.
    let address = match address.strip_prefix('/') {
        Some(rest) if !rest.starts_with('/') => format!("{origin}/{rest}"),
        _ => address.to_owned(),
    };
    let is_public = server.as_str() == "https://github.com";
    let home = match site.service {
        HostingService::GitHub if is_public => "https://avatars.githubusercontent.com",
        _ => &origin,
    };
    let rest = address.strip_prefix(home)?;
    rest.starts_with('/').then(|| match site.service {
        HostingService::GitLab if !address.contains('?') => format!("{address}?width={SIZE}"),
        _ => address,
    })
}

#[cfg(test)]
mod tests {
    use talea_core::{HostingService, ServerAddress};

    use super::Pictures;
    use crate::site::HostingSite;

    #[test]
    fn only_the_pictures_of_the_service_have_a_name() {
        let pictures = Pictures::default();
        let github = HostingSite::public(HostingService::GitHub).unwrap();
        let address = "https://avatars.githubusercontent.com/u/1?s=64&v=4";
        let id = pictures.recognize(&github, address).unwrap();
        assert_eq!(pictures.address_of(&id).as_deref(), Some(address));
        assert_eq!(pictures.recognize(&github, address), Some(id));

        let gitlab = HostingSite {
            service: HostingService::GitLab,
            server: ServerAddress::parse("https://example.com/gitlab").unwrap(),
        };
        let id = pictures
            .recognize(&gitlab, "/gitlab/uploads/1.png")
            .unwrap();
        let expected = "https://example.com/gitlab/uploads/1.png?width=64";
        assert_eq!(pictures.address_of(&id).as_deref(), Some(expected));

        for (site, refused) in [
            (&github, "https://secure.gravatar.com/avatar/1"),
            (
                &github,
                "https://avatars.githubusercontent.com.evil.example/1",
            ),
            (
                &github,
                "https://avatars.githubusercontent.com@evil.example/1",
            ),
            (&github, "http://avatars.githubusercontent.com/u/1"),
            (&github, "/u/1"),
            (&gitlab, "//evil.example/1.png"),
            (&gitlab, "https://example.com.evil.example/1.png"),
            (&gitlab, "http://example.com/1.png"),
            (&gitlab, "https://example.com/1.png\r\nX: 1"),
            (&gitlab, ""),
        ] {
            assert_eq!(pictures.recognize(site, refused), None, "{refused}");
        }
    }
}
