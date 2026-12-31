//! Windows Hello : signature par Windows, réglage et bouton de la fenêtre du coffre.
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, RichText};
use hublot_core::hello::{self, Refusal, Signer};
use windows::core::HSTRING;
use windows::Security::Credentials::{
    KeyCredential, KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialRetrievalResult, KeyCredentialStatus,
};
use windows::Security::Cryptography::CryptographicBuffer;
use zeroize::Zeroizing;

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};
use crate::vault_ui::{Mode, VaultDialog};

/// Clés Windows Hello de l'utilisateur. Jamais essayé sur un vrai PC : seulement sur le signataire simulé.
pub struct WindowsHello;

fn failed(e: windows::core::Error) -> Refusal {
    Refusal::Other(format!("0x{:08X}", e.code().0))
}

fn granted(status: KeyCredentialStatus) -> Result<(), Refusal> {
    match status {
        KeyCredentialStatus::Success => Ok(()),
        KeyCredentialStatus::UserCanceled | KeyCredentialStatus::UserPrefersPassword => Err(Refusal::Cancelled),
        KeyCredentialStatus::NotFound => Err(Refusal::Lost),
        KeyCredentialStatus::SecurityDeviceLocked => Err(Refusal::Blocked),
        other => Err(Refusal::Other(other.0.to_string())),
    }
}

fn credential(found: KeyCredentialRetrievalResult) -> Result<KeyCredential, Refusal> {
    granted(found.Status().map_err(failed)?)?;
    found.Credential().map_err(failed)
}

impl Signer for WindowsHello {
    fn available(&self) -> bool {
        KeyCredentialManager::IsSupportedAsync().and_then(|op| op.join()).unwrap_or(false)
    }

    fn create(&self, name: &str) -> Result<(), Refusal> {
        let made = KeyCredentialManager::RequestCreateAsync(&HSTRING::from(name), KeyCredentialCreationOption::ReplaceExisting)
            .and_then(|op| op.join())
            .map_err(failed)?;
        credential(made).map(|_| ())
    }

    fn sign(&self, name: &str, challenge: &[u8]) -> Result<Zeroizing<Vec<u8>>, Refusal> {
        let key = credential(KeyCredentialManager::OpenAsync(&HSTRING::from(name)).and_then(|op| op.join()).map_err(failed)?)?;
        let data = CryptographicBuffer::CreateFromByteArray(challenge).map_err(failed)?;
        let signed = key.RequestSignAsync(&data).and_then(|op| op.join()).map_err(failed)?;
        granted(signed.Status().map_err(failed)?)?;
        let mut out = windows::core::Array::<u8>::new();
        CryptographicBuffer::CopyToByteArray(&signed.Result().map_err(failed)?, &mut out).map_err(failed)?;
        Ok(Zeroizing::new(out.to_vec()))
    }

    fn delete(&self, name: &str) -> Result<(), Refusal> {
        KeyCredentialManager::DeleteAsync(&HSTRING::from(name)).and_then(|op| op.join()).map_err(failed)
    }
}

/// Réponse de Windows à « Windows Hello est-il disponible ? », demandée une fois.
#[derive(Default)]
pub struct HelloState {
    available: Option<bool>,
    asked: Option<Receiver<bool>>,
}

impl HublotApp {
    pub fn hello_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            RichText::new(tr!("Jamais essayé sur un vrai PC : seulement en simulation. Garde bien ton mot de passe maître.")).color(p.warn),
        );
        ui.add_space(theme::SPACE_M);
        if !self.demo && hello::enabled(&self.vault_path) {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::icon(ic::CHECK, 13.0).color(p.ok));
                ui.label(tr!("Actif pour ce coffre."));
                if ui.button(tr!("Couper")).clicked() {
                    self.forget_hello();
                }
            });
            return;
        }
        let state = &mut self.hello_state;
        if state.available.is_none() && state.asked.is_none() && !self.demo {
            let (tx, rx) = channel();
            let (signer, ctx) = (self.hello.clone(), ui.ctx().clone());
            std::thread::spawn(move || {
                let _ = tx.send(signer.available());
                ctx.request_repaint();
            });
            state.asked = Some(rx);
        }
        if let Some(yes) = state.asked.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (state.available, state.asked) = (Some(yes), None);
        }
        let ready = state.available == Some(true) && self.vault_exists();
        if ui.add_enabled_ui(ready, |ui| theme::icon_button(ui, ic::UNLOCK, tr!("Activer…")).clicked()).inner {
            self.vault_dialog = Some(VaultDialog::new(Mode::EnableHello));
        }
        let why = match self.hello_state.available {
            Some(false) => {
                tr!("Windows répond qu'il n'est pas disponible ici : aucun code PIN configuré, ou une règle de l'entreprise le bloque.")
            }
            Some(true) if !ready => tr!("Crée d'abord le coffre."),
            _ => return,
        };
        ui.add_space(theme::SPACE_S);
        ui.add(egui::Label::new(RichText::new(why).small().color(p.muted)).wrap());
    }

    /// Le mot de passe maître a changé, le coffre a été remplacé, ou l'option est coupée.
    pub fn forget_hello(&mut self) {
        if !hello::enabled(&self.vault_path) {
            return;
        }
        match hello::disable(&self.vault_path) {
            Ok(key) => {
                if let Some(key) = key {
                    // Le service de Windows peut être lent.
                    let signer = self.hello.clone();
                    std::thread::spawn(move || signer.delete(&key));
                }
                self.toasts.info(tr!("Windows Hello coupé : le mot de passe maître ouvre le coffre"));
            }
            Err(e) => self.toasts.error(tr!("Windows Hello : {e}", e = format_args!("{e:#}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{app, step};
    use hublot_core::hello::fake::Fake;
    use hublot_core::Vault;
    use std::path::Path;
    use std::sync::Arc;

    const MASTER: &str = "maître-fictif";

    fn lab(dir: &Path) -> (HublotApp, Arc<Fake>) {
        let mut a = app(dir);
        let params = hublot_core::vault::KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 };
        Vault::create_with(&a.vault_path, MASTER, params).unwrap();
        let fake = Arc::new(Fake::default());
        a.hello = fake.clone();
        (a, fake)
    }

    /// Images jusqu'à ce que la fenêtre du coffre se ferme ou affiche une erreur.
    fn settle(a: &mut HublotApp) -> Option<String> {
        loop {
            step(a, vec![]);
            match &a.vault_dialog {
                None => return None,
                Some(d) if !d.waiting() => return Some(d.error().to_string()),
                _ => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    }

    fn enable(a: &mut HublotApp, master: &str) -> Option<String> {
        let mut d = VaultDialog::new(Mode::EnableHello);
        d.type_master(master);
        d.submit(&a.ctx.clone(), &a.vault_path.clone(), None, &a.hello.clone());
        a.vault_dialog = Some(d);
        settle(a)
    }

    fn unlock(a: &mut HublotApp) -> Option<String> {
        a.ask_vault();
        let (ctx, path, signer) = (a.ctx.clone(), a.vault_path.clone(), a.hello.clone());
        a.vault_dialog.as_mut().unwrap().use_hello(&ctx, &path, &signer);
        settle(a)
    }

    #[test]
    fn active_ouvre_et_coupe() {
        let dir = tempfile::tempdir().unwrap();
        let (mut a, _) = lab(dir.path());
        assert!(enable(&mut a, "faux-maître").unwrap().contains("incorrect"));
        assert!(!hello::enabled(&a.vault_path));
        assert_eq!(enable(&mut a, MASTER), None);
        assert!(hello::enabled(&a.vault_path) && a.vault.is_none(), "activer n'ouvre pas le coffre");
        assert_eq!(unlock(&mut a), None);
        assert!(a.vault.is_some());
        a.lock();
        a.forget_hello();
        assert!(!hello::enabled(&a.vault_path));
    }

    #[test]
    fn refus_puis_mot_de_passe_maitre() {
        let dir = tempfile::tempdir().unwrap();
        let (mut a, fake) = lab(dir.path());
        assert_eq!(enable(&mut a, MASTER), None);
        *fake.refuse.lock().unwrap() = Some(Refusal::Cancelled);
        assert_eq!(unlock(&mut a).unwrap(), Refusal::Cancelled.to_string());
        // La même fenêtre accepte toujours le mot de passe maître.
        let (ctx, path, signer) = (a.ctx.clone(), a.vault_path.clone(), a.hello.clone());
        let d = a.vault_dialog.as_mut().unwrap();
        d.type_master(MASTER);
        d.submit(&ctx, &path, None, &signer);
        assert_eq!(settle(&mut a), None);
        assert!(a.vault.is_some());
    }

    /// Fermer la fenêtre pendant la question de Windows laisserait l'option s'activer sans le dire.
    #[test]
    fn echap_n_abandonne_pas_une_activation_en_cours() {
        struct Slow(Fake, std::sync::Mutex<std::sync::mpsc::Receiver<()>>);
        impl hublot_core::hello::Signer for Slow {
            fn available(&self) -> bool {
                true
            }
            fn create(&self, name: &str) -> Result<(), Refusal> {
                self.1.lock().unwrap().recv().unwrap();
                self.0.create(name)
            }
            fn sign(&self, name: &str, challenge: &[u8]) -> Result<zeroize::Zeroizing<Vec<u8>>, Refusal> {
                self.0.sign(name, challenge)
            }
            fn delete(&self, name: &str) -> Result<(), Refusal> {
                self.0.delete(name)
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let (mut a, _) = lab(dir.path());
        let (answer, wait) = std::sync::mpsc::channel();
        a.hello = Arc::new(Slow(Fake::default(), wait.into()));
        let mut d = VaultDialog::new(Mode::EnableHello);
        d.type_master(MASTER);
        d.submit(&a.ctx.clone(), &a.vault_path.clone(), None, &a.hello.clone());
        a.vault_dialog = Some(d);
        let key = |pressed| egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        step(&mut a, vec![]);
        step(&mut a, vec![key(true)]);
        step(&mut a, vec![key(false)]);
        let open = a.vault_dialog.is_some();
        answer.send(()).unwrap();
        assert!(open, "fermée pendant la question de Windows");
        assert_eq!(settle(&mut a), None);
        assert!(hello::enabled(&a.vault_path));
    }

    #[test]
    fn mot_de_passe_maitre_change_coupe_l_option() {
        let dir = tempfile::tempdir().unwrap();
        let (mut a, _) = lab(dir.path());
        assert_eq!(enable(&mut a, MASTER), None);
        let (ctx, path, signer) = (a.ctx.clone(), a.vault_path.clone(), a.hello.clone());
        a.vault = Some(Vault::open(&path, MASTER).unwrap());
        let mut d = VaultDialog::new(Mode::ChangeMaster);
        d.type_master("nouveau-maître");
        let done = d.submit(&ctx, &path, a.vault.as_mut(), &signer).unwrap();
        a.vault_done(done);
        assert!(!hello::enabled(&a.vault_path));
    }
}
