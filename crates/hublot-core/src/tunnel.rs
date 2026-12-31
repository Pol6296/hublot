//! Tunnel SSH : un port local, sur 127.0.0.1 seulement, relié à un serveur que
//! seul le rebond peut joindre. Il vit autant que l'onglet qui l'utilise.
//!
//! Pour une page web, le port local est aussi un proxy SOCKS5 : l'adresse et le
//! certificat du site restent les vrais, et ses noms sont résolus par le rebond.
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use russh::client::Handle;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::ssh::{failure, forward, open, runtime, Ask, Checker, Notify, Question, Shared, Status, Target};

/// Où mène le tunnel.
#[derive(Debug, Clone)]
pub struct Route {
    pub host: String,
    pub port: u16,
    /// Proxy SOCKS5 en plus du serveur visé.
    pub socks: bool,
}

/// Tunnel vivant ; le lâcher ferme le port local et la connexion au rebond.
pub struct Tunnel {
    shared: Arc<Shared>,
    port: u16,
    retry: mpsc::UnboundedSender<()>,
    task: tokio::task::AbortHandle,
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Tunnel {
    /// Écoute tout de suite, sur `prefer` s'il est libre ; les connexions attendent que le rebond soit prêt.
    pub fn start(via: Target, route: Route, prefer: u16, notify: Notify) -> Result<Self> {
        let bind = |p: u16| std::net::TcpListener::bind(("127.0.0.1", p));
        let listener = bind(prefer).or_else(|_| bind(0)).context(tr!("aucun port local disponible"))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let shared = Shared::new(notify);
        let (retry, mut rx) = mpsc::unbounded_channel();
        let s = shared.clone();
        let task = runtime().spawn(async move {
            let listener = match TcpListener::from_std(listener) {
                Ok(l) => l,
                Err(e) => return s.set_status(Status::Failed(tr!("port local : {e}", e = e))),
            };
            loop {
                let end = match open(via.clone(), s.clone()).await {
                    Ok(conn) => {
                        s.set_status(Status::Ready);
                        serve(&listener, conn.handle.clone(), &via.host, &route).await;
                        Status::Lost(tr!("Connexion à {} coupée", via.host))
                    }
                    Err(e) => failure(e),
                };
                s.ask.lock().unwrap().take();
                // Une demande faite pendant que le tunnel vivait encore ne compte pas.
                while rx.try_recv().is_ok() {}
                s.set_status(end);
                if rx.recv().await.is_none() {
                    return;
                }
                s.set_status(Status::Connecting);
            }
        });
        Ok(Self { shared, port, retry, task: task.abort_handle() })
    }

    /// Port local à utiliser à la place du serveur.
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    pub fn question(&self) -> Option<Question> {
        self.shared.ask.lock().unwrap().as_ref().map(|a| a.question.clone())
    }

    /// Retire la question en attente pour y répondre (ou l'annuler en la lâchant).
    pub fn take_ask(&self) -> Option<Ask> {
        self.shared.ask.lock().unwrap().take()
    }

    /// Relance un tunnel coupé ou refusé, sur le même port.
    pub fn reconnect(&self) {
        if matches!(self.status(), Status::Connecting | Status::Ready) {
            return;
        }
        self.shared.set_status(Status::Connecting);
        let _ = self.retry.send(());
    }
}

/// Relie chaque connexion locale au serveur, jusqu'à la perte du rebond.
async fn serve(listener: &TcpListener, handle: Arc<Handle<Checker>>, via: &str, route: &Route) {
    let mut links = tokio::task::JoinSet::new();
    let mut alive = tokio::time::interval(Duration::from_millis(500));
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((sock, _)) = accepted else { continue };
                let (handle, via, route) = (handle.clone(), via.to_string(), route.clone());
                links.spawn(async move { drop(link(sock, &handle, &via, &route).await) });
            }
            _ = alive.tick() => {
                while links.try_join_next().is_some() {}
                if handle.is_closed() {
                    return;
                }
            }
        }
    }
}

async fn link(mut sock: TcpStream, handle: &Handle<Checker>, via: &str, route: &Route) -> Result<()> {
    let _ = sock.set_nodelay(true);
    let mut first = [0u8];
    let socks = route.socks && sock.peek(&mut first).await? == 1 && first[0] == 5;
    let channel = if socks {
        let (host, port) = tokio::time::timeout(Duration::from_secs(10), socks_request(&mut sock)).await??;
        match forward(handle, via, &host, port).await {
            Ok(c) => {
                sock.write_all(&socks_reply(0)).await?;
                c
            }
            Err(e) => {
                // 4 : hôte injoignable.
                sock.write_all(&socks_reply(4)).await?;
                return Err(e);
            }
        }
    } else {
        forward(handle, via, &route.host, route.port).await?
    };
    tokio::io::copy_bidirectional(&mut sock, &mut channel.into_stream()).await?;
    Ok(())
}

fn socks_reply(code: u8) -> [u8; 10] {
    [5, code, 0, 1, 0, 0, 0, 0, 0, 0]
}

/// Demande SOCKS5 (RFC 1928) sans authentification ; seul CONNECT est accepté.
async fn socks_request(s: &mut TcpStream) -> Result<(String, u16)> {
    let mut head = [0u8; 2];
    s.read_exact(&mut head).await?;
    let mut methods = vec![0u8; head[1].into()];
    s.read_exact(&mut methods).await?;
    if head[0] != 5 || !methods.contains(&0) {
        s.write_all(&[5, 0xFF]).await?;
        bail!(tr!("client SOCKS non géré"));
    }
    s.write_all(&[5, 0]).await?;
    let mut req = [0u8; 4];
    s.read_exact(&mut req).await?;
    if req[1] != 1 {
        s.write_all(&socks_reply(7)).await?;
        bail!(tr!("commande SOCKS non gérée"));
    }
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        3 => {
            let n = s.read_u8().await?;
            let mut name = vec![0u8; n.into()];
            s.read_exact(&mut name).await?;
            String::from_utf8(name).context(tr!("nom d'hôte illisible"))?
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => {
            s.write_all(&socks_reply(8)).await?;
            bail!(tr!("adresse SOCKS non gérée"));
        }
    };
    Ok((host, s.read_u16().await?))
}
