//! Quanto basta di HTTP per i server di prova: una richiesta per connessione.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

use flate2::read::GzDecoder;

#[derive(Debug)]
pub struct Request {
    method: String,
    pub path: String,
    /// I nomi in minuscolo.
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// Una richiesta mai arrivata dalla rete.
    #[cfg(test)]
    pub fn about(path: &str, body: String) -> Self {
        Self {
            method: "POST".to_owned(),
            path: path.to_owned(),
            headers: Vec::new(),
            body: body.into_bytes(),
        }
    }

    /// Niente se la connessione si chiude prima della fine.
    pub fn read(stream: &mut TcpStream) -> Option<Self> {
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let first = read_line(&mut reader)?;
        let mut parts = first.split(' ');
        let (method, path) = (parts.next()?.to_owned(), parts.next()?.to_owned());
        let mut headers = Vec::new();
        loop {
            let line = read_line(&mut reader)?;
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':')?;
            headers.push((name.to_lowercase(), value.trim().to_owned()));
        }
        let mut request = Self {
            method,
            path,
            headers,
            body: Vec::new(),
        };
        if request.header("expect").is_some() {
            stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").ok()?;
        }
        let body = if request.header("transfer-encoding") == Some("chunked") {
            read_chunks(&mut reader)?
        } else {
            let length = request.header("content-length");
            let mut body = vec![0; length.map_or(Some(0), |length| length.parse().ok())?];
            reader.read_exact(&mut body).ok()?;
            body
        };
        request.body = if request.header("content-encoding") == Some("gzip") {
            let mut plain = Vec::new();
            GzDecoder::new(body.as_slice())
                .read_to_end(&mut plain)
                .ok()?;
            plain
        } else {
            body
        };
        Some(request)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let found = headers.find(|(known, _)| known == name)?;
        Some(&found.1)
    }

    pub fn account(&self) -> Option<&String> {
        let mut headers = self.headers.iter();
        headers
            .find(|(name, _)| name == "authorization")
            .map(|(_, account)| account)
    }

    /// Password con cui si fa riconoscere chi usa git.
    pub fn password(&self) -> Option<String> {
        let written = self.header("authorization")?.strip_prefix("Basic ")?;
        let account = String::from_utf8(from_base_64(written)).ok()?;
        Some(account.split_once(':')?.1.to_owned())
    }

    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.path)
    }

    /// Valore di una casella, in un modulo o in fondo all'indirizzo.
    pub fn field(&self, name: &str) -> Option<String> {
        let body = String::from_utf8_lossy(&self.body);
        let query = self.path.split_once('?').map_or("", |(_, query)| query);
        let mut fields = body.split('&').chain(query.split('&'));
        let found = fields.find_map(|field| field.split_once('=').filter(|(key, _)| *key == name));
        found.map(|(_, value)| decoded(value))
    }
}

fn read_line(reader: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    let read = reader.read_line(&mut line).ok()?;
    (read > 0).then(|| line.trim_end().to_owned())
}

/// Corpo di cui all'inizio non si sa la lunghezza: ogni pezzo la dichiara, e l'ultimo è vuoto.
fn read_chunks(reader: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let length = usize::from_str_radix(&read_line(reader)?, 16).ok()?;
        let mut part = vec![0; length];
        reader.read_exact(&mut part).ok()?;
        read_line(reader)?;
        if length == 0 {
            return Some(body);
        }
        body.extend(part);
    }
}

fn decoded(text: &str) -> String {
    let mut plain = Vec::new();
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        match byte {
            b'+' => plain.push(b' '),
            b'%' => {
                let code: String = bytes.by_ref().take(2).map(char::from).collect();
                plain.push(u8::from_str_radix(&code, 16).expect("a code after the percent sign"));
            }
            byte => plain.push(byte),
        }
    }
    String::from_utf8(plain).expect("text")
}

/// Comincia una risposta. `headers` sono righe complete.
pub fn start(stream: &mut TcpStream, code: u16, headers: &str, length: usize) {
    let head = format!(
        "HTTP/1.1 {code} Answer\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n"
    );
    // Se chi ha chiesto se n'è andato, non c'è nessuno a cui dirlo.
    let _ = stream.write_all(head.as_bytes());
}

pub fn answer(stream: &mut TcpStream, code: u16, headers: &str, content: &[u8]) {
    start(stream, code, headers, content.len());
    let _ = stream.write_all(content);
}

/// Saluta, e aspetta che anche l'altro abbia finito: chiudendo di colpo Windows può buttare la risposta, se chi l'ha
/// chiesta non l'ha ancora letta tutta.
pub fn close(mut stream: TcpStream) {
    const PATIENCE: Duration = Duration::from_secs(5);
    let is_open = stream.shutdown(Shutdown::Write).is_ok();
    if is_open && stream.set_read_timeout(Some(PATIENCE)).is_ok() {
        wait_until_closed(&mut stream);
    }
}

pub fn wait_until_closed(stream: &mut TcpStream) {
    let mut rest = Vec::new();
    // Finisce anche con un errore, se chi aspetta viene chiuso di forza.
    let _ = stream.read_to_end(&mut rest);
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn from_base_64(written: &str) -> Vec<u8> {
    let position = |letter: &u8| LETTERS.iter().position(|known| known == letter);
    let values: Vec<usize> = written.as_bytes().iter().filter_map(position).collect();
    let groups = values.chunks(4).flat_map(|group| {
        let bits = (0..4).fold(0, |bits, index| {
            bits << 6 | group.get(index).copied().unwrap_or(0)
        });
        let bytes = [16, 8, 0].map(|shift| u8::try_from(bits >> shift & 255).unwrap_or(0));
        bytes.into_iter().take(group.len() - 1)
    });
    groups.collect()
}

/// Intestazione con cui ci si fa riconoscere: nome e password in base 64.
pub fn basic_account(user: &str, password: &str) -> String {
    let account = format!("{user}:{password}");
    let groups = account.as_bytes().chunks(3).map(|group| {
        let bits = (0..3).fold(0, |bits, index| {
            bits << 8 | usize::from(group.get(index).copied().unwrap_or(0))
        });
        let letters = [18, 12, 6, 0].map(|shift| char::from(LETTERS[bits >> shift & 63]));
        let kept = group.len() + 1;
        let mut text: String = letters[..kept].iter().collect();
        text.push_str(&"=".repeat(4 - kept));
        text
    });
    format!("Basic {}", groups.collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::{basic_account, from_base_64};

    #[test]
    fn accounts_are_written_as_in_the_standard() {
        assert_eq!(
            basic_account("Aladdin", "open sesame"),
            "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ=="
        );
        for account in ["a:b", "ab:c", "abc:d", "giulia:però"] {
            let written = basic_account(account, "x");
            let read = from_base_64(written.trim_start_matches("Basic "));
            assert_eq!(read, format!("{account}:x").into_bytes());
        }
    }
}
