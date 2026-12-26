//! Avvio e arresto del servizio.

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener};
use std::time::Duration;

use axum_server::Handle;
use axum_server::tls_rustls::RustlsConfig;
use talea_app::App;
use thiserror::Error;

use crate::certificate::{CertificateError, LocalCertificate};
use crate::login_codes::LoginCodes;
use crate::routes::{ServiceState, router};

/// Tempo lasciato alle richieste in corso quando il servizio si ferma.
const SHUTDOWN_PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("port {port} is already in use")]
    PortInUse { port: u16 },
    #[error("the service cannot listen on port {port}")]
    Listen { port: u16, source: io::Error },
    #[error("the service stopped unexpectedly")]
    Stopped(#[source] io::Error),
    #[error(transparent)]
    Certificate(#[from] CertificateError),
}

/// Servizio pronto a rispondere: la porta è già occupata, quindi il link di accesso funziona.
#[derive(Debug)]
pub struct Service {
    listeners: Vec<TcpListener>,
    port: u16,
    tls: RustlsConfig,
    state: ServiceState,
}

impl Service {
    /// Occupa la porta sui soli indirizzi di loopback. Con la porta 0 sceglie il sistema.
    pub fn bind(
        app: App,
        certificate: &LocalCertificate,
        login_codes: LoginCodes,
        port: u16,
    ) -> Result<Self, ServiceError> {
        let tls = RustlsConfig::from_config(certificate.tls_config()?);
        let (listeners, port) = listen_on_loopback(port)?;
        Ok(Self {
            listeners,
            port,
            tls,
            state: ServiceState::new(app, login_codes),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Risponde alle richieste finché `stop` non si completa.
    pub async fn run(self, stop: impl Future<Output = ()>) -> Result<(), ServiceError> {
        let handle = Handle::new();
        let mut servers = tokio::task::JoinSet::new();
        for listener in self.listeners {
            let routes = router(self.state.clone()).into_make_service();
            let server = axum_server::from_tcp_rustls(listener, self.tls.clone())
                .map_err(ServiceError::Stopped)?
                .handle(handle.clone());
            servers.spawn(server.serve(routes));
        }
        tokio::select! {
            finished = servers.join_next() => {
                let finished = finished.unwrap_or(Ok(Ok(())));
                finished.map_err(io::Error::other).flatten().map_err(ServiceError::Stopped)?;
            }
            () = stop => handle.graceful_shutdown(Some(SHUTDOWN_PATIENCE)),
        }
        while let Some(finished) = servers.join_next().await {
            finished
                .map_err(io::Error::other)
                .flatten()
                .map_err(ServiceError::Stopped)?;
        }
        self.state.app().finish_changes().await;
        Ok(())
    }
}

/// `localhost` può portare a entrambi gli indirizzi: se uno fosse di un altro programma, il
/// browser potrebbe consegnare a lui il codice di accesso.
fn listen_on_loopback(port: u16) -> Result<(Vec<TcpListener>, u16), ServiceError> {
    let first = listen(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
        .map_err(|error| describe(error, port))?;
    let port = first
        .local_addr()
        .map_err(|error| describe(error, port))?
        .port();
    let listeners = match listen(SocketAddr::from((Ipv6Addr::LOCALHOST, port))) {
        Ok(second) => vec![first, second],
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            return Err(describe(error, port));
        }
        Err(error) => {
            tracing::info!(%error, "IPv6 is not available, listening on IPv4 only");
            vec![first]
        }
    };
    Ok((listeners, port))
}

fn listen(address: SocketAddr) -> io::Result<TcpListener> {
    let listener = TcpListener::bind(address)?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

fn describe(error: io::Error, port: u16) -> ServiceError {
    match error.kind() {
        io::ErrorKind::AddrInUse => ServiceError::PortInUse { port },
        _ => ServiceError::Listen {
            port,
            source: error,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{ServiceError, listen_on_loopback};

    #[test]
    fn service_listens_only_on_loopback() {
        let (listeners, port) = listen_on_loopback(0).unwrap();
        for listener in listeners {
            let address = listener.local_addr().unwrap();
            assert!(address.ip().is_loopback(), "{address}");
            assert_eq!(address.port(), port);
        }
    }

    #[test]
    fn occupied_port_is_reported() {
        let (_listeners, port) = listen_on_loopback(0).unwrap();
        let error = listen_on_loopback(port).unwrap_err();
        assert!(
            matches!(error, ServiceError::PortInUse { port: found } if found == port),
            "{error}"
        );
    }
}
