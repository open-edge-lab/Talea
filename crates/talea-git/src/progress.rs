//! Avanzamento di un comando in rete. Git lo scrive fra gli errori, riscrivendo più volte la stessa riga.

use talea_core::{Transfer, TransferPhase};

/// Una riga più lunga non parla di avanzamento. Può scriverla l'altro computer, senza mai andare a capo.
const LONGEST_LINE: usize = 4096;

/// Separa l'avanzamento da ciò che chi legge vuole sapere.
#[derive(Debug, Default)]
pub struct ProgressSieve {
    line: Vec<u8>,
    /// L'inizio di questa riga è già stato consegnato: era troppo lunga.
    is_long: bool,
    /// L'ultima riga è finita tornando all'inizio: se ora comincia altro, lo copre.
    is_covered: bool,
}

impl ProgressSieve {
    /// Consegna a `keep` le righe intere che non parlano di avanzamento. Restituisce l'ultimo che ha visto.
    pub fn sift(&mut self, part: &[u8], mut keep: impl FnMut(&[u8])) -> Option<Transfer> {
        let mut latest = None;
        for &byte in part {
            if self.is_covered && byte != b'\n' {
                self.line.clear();
            }
            self.is_covered = byte == b'\r' && !self.is_long;
            if self.is_long || self.line.len() == LONGEST_LINE {
                self.is_long = byte != b'\n';
                keep(&std::mem::take(&mut self.line));
                keep(&[byte]);
                continue;
            }
            match byte {
                b'\r' => latest = transfer_in(&self.line).or(latest),
                b'\n' => {
                    let line = std::mem::take(&mut self.line);
                    let transfer = transfer_in(&line);
                    if transfer.is_none() && !is_summary(&line) {
                        keep(&line);
                        keep(b"\n");
                    }
                    latest = transfer.or(latest);
                }
                byte => self.line.push(byte),
            }
        }
        latest
    }

    /// Ciò che è rimasto senza un a capo.
    pub fn rest(&mut self) -> Vec<u8> {
        let rest = std::mem::take(&mut self.line);
        if transfer_in(&rest).is_some() {
            Vec::new()
        } else {
            rest
        }
    }
}

/// Riga come `remote: Counting objects:  33% (1/3)`: chi la scrive può essere anche l'altro computer.
fn transfer_in(line: &[u8]) -> Option<Transfer> {
    let line = std::str::from_utf8(line).ok()?;
    let line = line.strip_prefix("remote: ").unwrap_or(line);
    let (title, amount) = line.split_once(':')?;
    let phase = match title {
        "Enumerating objects"
        | "Counting objects"
        | "Compressing objects"
        | "Finding sources"
        | "Checking connectivity" => TransferPhase::Preparing,
        "Receiving objects" | "Unpacking objects" | "Writing objects" => TransferPhase::Moving,
        "Resolving deltas" => TransferPhase::Assembling,
        "Updating files" | "Filtering content" => TransferPhase::WritingFiles,
        _ => return None,
    };
    let percent = amount.split_once('%');
    let percent = percent.and_then(|(percent, _)| percent.trim_start().parse().ok());
    Some(Transfer {
        phase,
        // Quanto manca a decidere non dice quanto manca alla fine.
        percent: percent.filter(|_| phase != TransferPhase::Preparing),
        bytes: amount.split(", ").find_map(bytes_in),
    })
}

/// Quantità come `1.20 MiB | 2.00 MiB/s`, dove la seconda è la velocità.
fn bytes_in(amount: &str) -> Option<u64> {
    const DECIMALS: u64 = 100;
    let (number, unit) = amount.split(" | ").next()?.trim().split_once(' ')?;
    let size: u64 = match unit {
        "bytes" => 1,
        "KiB" => 1 << 10,
        "MiB" => 1 << 20,
        "GiB" => 1 << 30,
        _ => return None,
    };
    let (whole, hundredths) = number.split_once('.').unwrap_or((number, "0"));
    let (whole, hundredths): (u64, u64) = (whole.parse().ok()?, hundredths.parse().ok()?);
    let whole = whole.checked_mul(size)?;
    whole.checked_add(hundredths.checked_mul(size)? / DECIMALS)
}

/// Riepiloghi che git scrive alla fine di ogni passo.
fn is_summary(line: &[u8]) -> bool {
    let line = line.strip_prefix(b"remote: ").unwrap_or(line);
    line.starts_with(b"Delta compression using up to ") || line.starts_with(b"Total ")
}

#[cfg(test)]
mod tests {
    use talea_core::{Transfer, TransferPhase};

    use super::ProgressSieve;

    /// Ciò che resta di un testo che arriva a pezzi di `size` byte, e l'ultimo avanzamento.
    fn sifted(text: &str, size: usize) -> (String, Option<Transfer>) {
        let mut sieve = ProgressSieve::default();
        let (mut kept, mut latest) = (Vec::new(), None);
        for part in text.as_bytes().chunks(size) {
            let seen = sieve.sift(part, |line| kept.extend_from_slice(line));
            latest = seen.or(latest);
        }
        kept.extend(sieve.rest());
        (String::from_utf8(kept).unwrap(), latest)
    }

    #[test]
    fn progress_is_told_apart_from_messages_wherever_they_are_cut() {
        let text = "remote: Enumerating objects: 5, done.        \nremote: Counting objects:  20% (1/5)        \r\
            remote: Counting objects: 100% (5/5), done.        \nremote: Total 3 (delta 1), reused 0 (delta 0)        \n\
            remote: Welcome, però 🌱\r\nReceiving objects:  33% (1/3)\rReceiving objects:  66% (2/3), 1.20 MiB | 2.00 MiB/s\r";
        for size in 1..40 {
            let (kept, latest) = sifted(text, size);
            assert_eq!(kept, "remote: Welcome, però 🌱\n", "{size}");
            let expected = Transfer {
                phase: TransferPhase::Moving,
                percent: Some(66),
                bytes: Some(1_258_291),
            };
            assert_eq!(latest, Some(expected), "{size}");
        }
    }

    /// Quanto conservarne lo decide chi riceve le parti, che qui non devono accumularsi.
    #[test]
    fn a_line_without_an_end_is_not_kept_here() {
        let mut sieve = ProgressSieve::default();
        let mut received = 0;
        for _ in 0..100 {
            let part = [b'x'; 10_000];
            assert_eq!(sieve.sift(&part, |line| received += line.len()), None);
            assert!(sieve.line.len() <= super::LONGEST_LINE);
        }
        assert_eq!(received, 1_000_000);
        let long = "y".repeat(super::LONGEST_LINE + 1);
        let text = format!("{long}\rz\nReceiving objects:  50% (1/2)\rfatal: no\n");
        for size in [1, 7, 5000] {
            let (kept, latest) = sifted(&text, size);
            assert_eq!(kept, format!("{long}\rz\nfatal: no\n"), "{size}");
            assert!(latest.is_some());
        }
    }

    #[test]
    fn a_covered_line_is_not_a_message() {
        let (kept, latest) = sifted("checking 1 of 9\rchecking 9 of 9\nfatal: no\nrest", 3);
        assert_eq!(kept, "checking 9 of 9\nfatal: no\nrest");
        assert_eq!(latest, None);
    }

    #[test]
    fn every_phase_is_recognized() {
        for (line, phase, percent, bytes) in [
            (
                "Counting objects:  50% (1/2)",
                TransferPhase::Preparing,
                None,
                None,
            ),
            (
                "Writing objects:   0% (1/900), 17 bytes | 17.00 KiB/s",
                TransferPhase::Moving,
                Some(0),
                Some(17),
            ),
            (
                "Resolving deltas: 100% (9/9), done.",
                TransferPhase::Assembling,
                Some(100),
                None,
            ),
            (
                "Updating files:  45% (450/1000)",
                TransferPhase::WritingFiles,
                Some(45),
                None,
            ),
        ] {
            let (kept, latest) = sifted(&format!("{line}\r"), 100);
            let expected = Transfer {
                phase,
                percent,
                bytes,
            };
            assert_eq!((kept.as_str(), latest), ("", Some(expected)), "{line}");
        }
    }
}
