//! Il canale vero e proprio: una pipe con nome su Windows, un socket in una cartella privata altrove.

use std::ffi::{OsStr, OsString};
use std::io;

/// Dove si trova. Lo conosce solo chi è stato avviato dal comando in corso.
#[derive(Debug, Clone)]
pub struct Address(OsString);

impl Address {
    pub fn as_os_str(&self) -> &OsStr {
        &self.0
    }
}

impl From<OsString> for Address {
    fn from(address: OsString) -> Self {
        Self(address)
    }
}

#[cfg(windows)]
mod platform {
    use std::time::{Duration, Instant};

    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

    use super::{Address, io};

    /// `ERROR_PIPE_BUSY`.
    const PIPE_BUSY: i32 = 231;
    const PATIENCE: Duration = Duration::from_secs(10);
    const NEXT_TRY: Duration = Duration::from_millis(20);

    #[derive(Debug)]
    pub struct Listener {
        address: Address,
        /// In attesa del prossimo.
        waiting: NamedPipeServer,
    }

    impl Listener {
        pub fn open(name: &str) -> io::Result<(Address, Self)> {
            let address = Address(format!(r"\\.\pipe\talea-{name}").into());
            let waiting = ServerOptions::new()
                // Se qualcuno avesse già preso questo nome, le domande arriverebbero a lui.
                .first_pipe_instance(true)
                .reject_remote_clients(true)
                .create(&address.0)?;
            let listener = Self {
                address: address.clone(),
                waiting,
            };
            Ok((address, listener))
        }

        pub async fn next(&mut self) -> io::Result<NamedPipeServer> {
            self.waiting.connect().await?;
            let following = ServerOptions::new()
                .reject_remote_clients(true)
                .create(&self.address.0)?;
            Ok(std::mem::replace(&mut self.waiting, following))
        }
    }

    impl Address {
        pub fn connect(&self) -> io::Result<std::fs::File> {
            let mut options = std::fs::File::options();
            let options = options.read(true).write(true);
            let started = Instant::now();
            loop {
                match options.open(&self.0) {
                    // Un altro è arrivato un attimo prima, e chi risponde non è ancora pronto per il prossimo.
                    Err(error)
                        if error.raw_os_error() == Some(PIPE_BUSY)
                            && started.elapsed() < PATIENCE =>
                    {
                        std::thread::sleep(NEXT_TRY);
                    }
                    opened => return opened,
                }
            }
        }
    }
}

#[cfg(unix)]
mod platform {
    use tempfile::TempDir;
    use tokio::net::{UnixListener, UnixStream};

    use super::{Address, io};

    #[derive(Debug)]
    pub struct Listener {
        waiting: UnixListener,
        /// Solo l'utente ci può entrare. Sparisce insieme al canale.
        _folder: TempDir,
    }

    impl Listener {
        /// Il nome qui non serve: la cartella ne ha già uno che nessuno conosce, e un socket non ne accetta di lunghi.
        pub fn open(_: &str) -> io::Result<(Address, Self)> {
            let folder = tempfile::Builder::new().prefix("talea-").tempdir()?;
            let place = folder.path().join("ask");
            let waiting = UnixListener::bind(&place)?;
            let listener = Self {
                waiting,
                _folder: folder,
            };
            Ok((Address(place.into_os_string()), listener))
        }

        pub async fn next(&mut self) -> io::Result<UnixStream> {
            self.waiting.accept().await.map(|(stream, _)| stream)
        }
    }

    impl Address {
        pub fn connect(&self) -> io::Result<std::os::unix::net::UnixStream> {
            std::os::unix::net::UnixStream::connect(&self.0)
        }
    }
}

pub use self::platform::Listener;
