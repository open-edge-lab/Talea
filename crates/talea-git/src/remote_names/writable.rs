//! Nomi che git non può dare a un file.
//!
//! Un branch come `aux` su Windows non si può ricordare. Le versioni recenti di git, invece di lasciarlo stare, non
//! aggiornano nemmeno gli altri.

/// Nomi che per Windows sono dispositivi, anche seguiti da un punto e da altro.
const DEVICES: [&str; 6] = ["aux", "con", "conin$", "conout$", "nul", "prn"];

/// Seguiti da una cifra.
const PORTS: [&str; 2] = ["com", "lpt"];

/// Vero se qui un branch con questo nome si può ricordare. Che sia un nome ammesso da git lo si è già controllato.
pub(crate) fn can_be_a_file(name: &str) -> bool {
    !cfg!(windows) || name.split('/').all(is_allowed)
}

fn is_allowed(part: &str) -> bool {
    let start = part.split('.').next().unwrap_or(part).to_lowercase();
    let is_port = PORTS.iter().any(|port| {
        let number = start.strip_prefix(port).map(str::as_bytes);
        matches!(number, Some([b'1'..=b'9']))
    });
    let is_device = is_port || DEVICES.contains(&start.as_str());
    !is_device && !part.ends_with('.') && !part.contains(['<', '>', '"', '|'])
}

#[cfg(test)]
mod tests {
    use super::is_allowed;

    #[test]
    fn a_device_cannot_be_a_file() {
        let allowed = [
            "main",
            "auxiliary",
            "com",
            "com10",
            "lpt0",
            "x.aux",
            "console",
        ];
        for name in allowed {
            assert!(is_allowed(name), "{name}");
        }
        let refused = [
            "aux", "AUX.txt", "Con", "nul", "com1", "LPT9.a", "fix<1>", "a|b", "\"a\"", "a.",
        ];
        for name in refused {
            assert!(!is_allowed(name), "{name}");
        }
    }
}
