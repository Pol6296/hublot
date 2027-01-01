//! Fin de validité des certificats des pages web : lue à l'ouverture d'une page, et une fois
//! par jour pour les fiches suivies par « État en direct ». Rien n'est envoyé au site.
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use hublot_core::launch::web_url;
use hublot_core::live::Health;
use hublot_core::overview::{cert_text, CertReading, CertState};
use hublot_core::{Entry, Protocol};
use uuid::Uuid;

use crate::app::HublotApp;
use crate::backup_ui::now_unix;

const DAY: u64 = 86_400;
/// Après une lecture ratée.
const RETRY: Duration = Duration::from_secs(3600);
const LOOK: Duration = Duration::from_secs(60);

type Read = (Uuid, String, Option<u64>);

pub struct Certs {
    tx: Sender<Read>,
    rx: Receiver<Read>,
    tried: HashMap<Uuid, Instant>,
    looked: Option<Instant>,
}

impl Default for Certs {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, tried: HashMap::new(), looked: None }
    }
}

/// Page dont le certificat se lit directement : ni rebond, ni HTTP.
fn page(e: &Entry) -> Option<String> {
    (e.protocol == Protocol::Web && e.jump().is_none()).then(|| web_url(e)).filter(|u| u.starts_with("https://"))
}

impl HublotApp {
    /// Certificat connu de la fiche, tant que son adresse n'a pas changé.
    pub fn cert_of(&self, e: &Entry) -> Option<&CertReading> {
        let c = self.dashboard.readings.get(&e.id)?.cert.as_ref()?;
        (page(e)? == c.url).then_some(c)
    }

    /// Page ouverte dans Hublot : son certificat est relu s'il date d'hier, ou s'il inquiète.
    pub fn cert_of_page(&mut self, id: Uuid, url: &str) {
        let Some(e) = self.db.get(id).map(|e| self.effective(e).entry) else { return };
        let Some(own) = page(&e).filter(|own| hublot_core::bitwarden::same_origin(own, url)) else { return };
        let now = now_unix();
        if self.cert_of(&e).is_none_or(|c| now >= c.at + DAY || c.state(now) != CertState::Good) {
            self.read_cert(id, own);
        }
    }

    fn read_cert(&mut self, id: Uuid, url: String) {
        if self.demo {
            return;
        }
        self.certs.tried.insert(id, Instant::now());
        let (tx, ctx) = (self.certs.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let end = crate::http::cert_expiry(&url);
            let _ = tx.send((id, url, end));
            ctx.request_repaint();
        });
    }

    pub fn poll_certs(&mut self, ctx: &egui::Context) {
        while let Ok((id, url, end)) = self.certs.rx.try_recv() {
            if let Some(expires) = end {
                self.keep_cert(id, CertReading { at: now_unix(), expires, url });
            }
        }
        if self.demo || self.certs.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return;
        }
        self.certs.looked = Some(Instant::now());
        // Seules les fiches qui répondent : un VPN fermé ou un serveur éteint n'est pas dérangé. Une à la fois.
        let now = now_unix();
        let due = self.db.entries.iter().find_map(|e| {
            let fresh = |id| self.certs.tried.get(&id).is_some_and(|t| t.elapsed() < RETRY);
            if self.health.of(e.id) != Some(Health::Up) || fresh(e.id) {
                return None;
            }
            let url = page(e)?;
            self.cert_of(e).is_none_or(|c| now >= c.at + DAY).then_some((e.id, url))
        });
        if let Some((id, url)) = due {
            self.read_cert(id, url);
            ctx.request_repaint_after(LOOK);
        }
    }

    /// Retient une date, et prévient d'un certificat expiré ou qui va l'être : une fois par jour au plus.
    fn keep_cert(&mut self, id: Uuid, c: CertReading) {
        let Some(name) = self.db.get(id).map(|e| e.name.clone()) else { return };
        let r = self.dashboard.readings.entry(id).or_default();
        let told = r.cert.as_ref().is_some_and(|old| old.expires == c.expires && c.at < old.at + DAY);
        let state = c.state(c.at);
        if !told && state != CertState::Good {
            let text = tr!("{name} : certificat {}", cert_text(&c, c.at), name = name);
            if state == CertState::Expired {
                self.toasts.error(text);
            } else {
                self.toasts.warn(text);
            }
        }
        // Une nouvelle lecture dans la journée ne repousse pas le prochain avis.
        let at = if told { r.cert.as_ref().map_or(c.at, |old| old.at) } else { c.at };
        r.cert = Some(CertReading { at, ..c });
        self.dashboard.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'avis ne revient pas à chaque ouverture de la page, mais un certificat changé est annoncé aussitôt.
    #[test]
    fn un_avis_par_jour_et_par_certificat() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = crate::app::tests::app(dir.path());
        let e = Entry { host: "127.77.20.1".into(), ..Entry::new("pare-feu", Protocol::Web) };
        let id = e.id;
        app.db.upsert(e);
        let cert = |at, expires| CertReading { at, expires, url: "https://127.77.20.1".into() };
        let now = now_unix();
        let count = |app: &HublotApp| app.toasts.texts().iter().filter(|t| t.contains("pare-feu : certificat")).count();
        app.keep_cert(id, cert(now, now + 200 * DAY));
        assert_eq!(count(&app), 0);
        app.keep_cert(id, cert(now, now + 10 * DAY));
        app.keep_cert(id, cert(now + 60, now + 10 * DAY));
        assert_eq!(count(&app), 1);
        app.keep_cert(id, cert(now + DAY + 1, now + 10 * DAY));
        assert_eq!(count(&app), 2);
        let e = app.db.get(id).unwrap().clone();
        assert!(app.cert_of(&e).is_some());
        // Fiche déplacée sur un autre serveur : l'ancien certificat ne la concerne plus.
        assert!(app.cert_of(&Entry { host: "127.77.20.2".into(), ..e.clone() }).is_none());
        assert!(app.cert_of(&Entry { port: 80, ..e }).is_none());
    }
}
