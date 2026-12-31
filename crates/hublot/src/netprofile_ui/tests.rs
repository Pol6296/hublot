//! Cartes simulées : aucun essai ne lit ni ne règle une vraie carte.
use super::*;
use hublot_core::netprofile::{Machine, Stage, Step};

/// Windows simulé, partagé avec le fil qui applique.
struct Fake {
    cards: Mutex<Vec<Card>>,
    /// Ce que répond la demande d'autorisation ; `None` : acceptée.
    answer: Option<Outcome>,
    refuse_dns: bool,
    slow: Duration,
    asked: Mutex<Vec<Request>>,
}

struct Hands<'a>(&'a Fake);

impl Machine for Hands<'_> {
    fn read(&mut self, id: Uuid) -> Option<Card> {
        self.0.cards.lock().unwrap().iter().find(|c| c.id == id).cloned()
    }

    fn run(&mut self, id: Uuid, step: &Step) -> bool {
        let mut cards = self.0.cards.lock().unwrap();
        let Some(c) = cards.iter_mut().find(|c| c.id == id) else { return false };
        match step {
            Step::Dhcp => (c.config.addresses, c.config.gateway) = (vec![], None),
            Step::Fixed(a, g) => {
                (c.config.addresses, c.config.gateway) = (vec![*a], *g);
                c.live.addresses = vec![*a];
            }
            Step::Add(a) => c.config.addresses.push(*a),
            Step::Dns(Some(_)) if self.0.refuse_dns => return false,
            Step::DnsAuto => c.config.dns.clear(),
            Step::Dns(d) => c.config.dns = d.iter().copied().collect(),
            Step::AddDns(d, _) => c.config.dns.push(*d),
        }
        if !c.config.dns.is_empty() {
            c.live.dns = c.config.dns.clone();
        }
        true
    }

    fn wait(&mut self) {}
}

impl Backend for Fake {
    fn cards(&self) -> Result<Vec<Card>, String> {
        std::thread::sleep(self.slow);
        Ok(self.cards.lock().unwrap().clone())
    }

    fn apply(&self, request: &Request, _: isize, phase: &dyn Fn(Phase)) -> Outcome {
        phase(Phase::Asking);
        self.asked.lock().unwrap().push(request.clone());
        // La demande passe par la même écriture stricte que vers le vrai programme élevé.
        let request = Request::decode(&request.encode()).expect("demande valable");
        self.answer.unwrap_or_else(|| net::apply(&mut Hands(self), &request))
    }

    fn pause(&self) {}
}

fn fake() -> Fake {
    Fake { cards: Mutex::new(crate::demo::cards()), answer: None, refuse_dns: false, slow: Duration::ZERO, asked: Mutex::default() }
}

struct Bench {
    ctx: egui::Context,
    state: NetState,
    settings: Settings,
    saves: usize,
    demo: bool,
}

impl Bench {
    fn new(backend: Fake) -> (Self, Arc<Fake>) {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let backend = Arc::new(backend);
        let state = NetState { backend: Some(backend.clone()), ..Default::default() };
        let mut b = Self { ctx, state, settings: Settings::default(), saves: 0, demo: false };
        b.settings.net_profiles = crate::demo::database().settings.net_profiles;
        b.until(|b| !b.state.cards.is_empty());
        (b, backend)
    }

    /// Une image ; rend les textes dessinés et leur place.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(egui::Rect, String)> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 1400.0));
        let input = egui::RawInput { screen_rect: Some(screen), events, focused: true, ..Default::default() };
        let (state, settings, demo) = (&mut self.state, &mut self.settings, self.demo);
        let mut saved = false;
        let mut out = self.ctx.run_ui(input, |ui| saved |= state.ui(ui, &theme::DARK, settings, demo));
        out.textures_delta.clear();
        self.saves += saved as usize;
        let text = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) => Some((t.visual_bounding_rect(), t.galley.text().to_string())),
            _ => None,
        };
        out.shapes.iter().filter_map(text).collect()
    }

    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(10), "rien n'arrive");
            self.frame(vec![]);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn texts(&mut self) -> String {
        self.frame(vec![]);
        self.frame(vec![]).into_iter().map(|t| t.1).collect::<Vec<_>>().join("\n")
    }

    /// Clique le `rank`-ième texte qui se termine ainsi (les boutons commencent par leur icône).
    fn click(&mut self, text: &str, rank: usize) {
        self.frame(vec![]);
        let shown = self.frame(vec![]);
        let hits: Vec<_> = shown.iter().filter(|t| t.1.ends_with(text)).collect();
        let pos = hits.get(rank).unwrap_or_else(|| panic!("« {text} » absent")).0.center();
        let press =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        self.frame(vec![egui::Event::PointerMoved(pos)]);
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
    }

    /// Ouvre la confirmation du profil nommé, puis accepte.
    fn apply(&mut self, name: &str) {
        let profile = net::provided().into_iter().chain(self.settings.net_profiles.clone()).find(|p| p.name == name).unwrap();
        self.state.confirm = Some(order(&self.state.cards[0].clone(), &profile));
        let shown = self.texts();
        assert!(shown.contains("Maintenant") && shown.contains("Après") && shown.contains("VPN"), "{shown}");
        assert!(shown.contains("autorisation d'un administrateur"), "{shown}");
        // Le dernier « Appliquer » dessiné est celui de la fenêtre, au-dessus de la liste.
        let n = self.frame(vec![]).iter().filter(|t| t.1.ends_with("Appliquer")).count();
        self.click("Appliquer", n - 1);
        assert!(self.state.job.is_some(), "application lancée");
        self.until(|b| b.state.job.is_none());
    }

    fn previous(&self) -> Option<&NetConfig> {
        self.settings.net_previous.get(&crate::demo::cards()[0].id.to_string())
    }
}

#[test]
fn profil_applique_puis_retabli() {
    let (mut b, backend) = Bench::new(fake());
    b.apply("Baie Armateur du Nord");
    let (tone, text) = b.state.result.clone().unwrap();
    assert_eq!(tone, Tone::Good, "{text}");
    assert_eq!(b.previous(), Some(&NetConfig::default()), "la configuration d'avant est gardée");
    assert!(b.saves > 0, "dans le carnet");
    assert!(b.texts().contains("En service"));
    // Retour : même fenêtre, même chemin.
    b.click("Rétablir la configuration précédente", 0);
    let order = b.state.confirm.clone().expect("confirmation demandée");
    assert!(order.restoring && order.config == NetConfig::default());
    assert_eq!(backend.asked.lock().unwrap().len(), 1, "rien avant la confirmation");
    b.click("Rétablir", 0);
    b.until(|b| b.state.job.is_none());
    assert_eq!(backend.cards.lock().unwrap()[0].config, NetConfig::default());
    assert_eq!(b.previous(), Some(&b.settings.net_profiles[0].config));
}

#[test]
fn autorisation_refusee() {
    let (mut b, _) = Bench::new(Fake { answer: Some(Outcome::Declined), ..fake() });
    let old = b.settings.net_profiles[1].config.clone();
    b.settings.net_previous.insert(crate::demo::cards()[0].id.to_string(), old.clone());
    b.apply("Baie Armateur du Nord");
    assert!(b.state.result.as_ref().unwrap().1.contains("rien n'a changé"));
    assert_eq!(b.previous(), Some(&old), "l'ancienne configuration précédente reste la bonne");
}

#[test]
fn echec_partiel_puis_retour() {
    let (mut b, backend) = Bench::new(Fake { refuse_dns: true, ..fake() });
    b.apply("Baie Armateur du Nord");
    let (tone, text) = b.state.result.clone().unwrap();
    assert!(tone == Tone::Bad && text.contains("DNS") && text.contains("remise"), "{text}");
    assert_eq!(backend.cards.lock().unwrap()[0].config, NetConfig::default());
    assert_eq!(b.previous(), None, "la carte est comme avant : rien à rétablir");
}

#[test]
fn retour_rate_garde_la_configuration_d_avant() {
    let (mut b, backend) = Bench::new(Fake { answer: Some(Outcome::Stuck(Stage::Address)), ..fake() });
    backend.cards.lock().unwrap()[0].config.dns = vec![[9, 9, 9, 9].into()];
    b.apply("DHCP + DNS Google");
    assert!(b.state.result.as_ref().unwrap().1.contains("n'a pas pu être remise"));
    assert_eq!(b.previous(), Some(&NetConfig::default()));
}

#[test]
fn deux_echecs_de_suite_gardent_la_bonne_configuration() {
    let (mut b, backend) = Bench::new(Fake { answer: Some(Outcome::Late), ..fake() });
    b.apply("DHCP + DNS Google");
    let broken = vec![[9, 9, 9, 9].into()];
    backend.cards.lock().unwrap()[0].config.dns = broken.clone();
    b.state.read_at = None;
    b.until(|b| b.state.cards[0].config.dns == broken);
    // Le retour échoue à son tour.
    b.click("Rétablir la configuration précédente", 0);
    b.click("Rétablir", 0);
    b.until(|b| b.state.job.is_none());
    assert_eq!(b.previous(), Some(&NetConfig::default()), "retour raté");
    // Un autre profil échoue aussi.
    b.apply("DHCP + DNS Cloudflare");
    assert_eq!(b.previous(), Some(&NetConfig::default()), "autre profil");
}

#[test]
fn carte_retiree_pendant_la_question() {
    let (mut b, backend) = Bench::new(fake());
    let profile = b.settings.net_profiles[0].clone();
    b.state.confirm = Some(order(&b.state.cards[0].clone(), &profile));
    b.state.cards.remove(0);
    assert!(b.texts().contains("n'est plus là"));
    assert!(backend.asked.lock().unwrap().is_empty());
}

#[test]
fn demo_n_applique_rien() {
    let (mut b, backend) = Bench::new(fake());
    b.demo = true;
    let profile = b.settings.net_profiles[0].clone();
    b.state.confirm = Some(order(&b.state.cards[0].clone(), &profile));
    assert!(b.texts().contains("Mode démo"));
    let n = b.frame(vec![]).iter().filter(|t| t.1.ends_with("Appliquer")).count();
    b.click("Appliquer", n - 1);
    assert!(b.state.job.is_none() && backend.asked.lock().unwrap().is_empty());
}

#[test]
fn profil_cree_apres_correction() {
    let (mut b, _) = Bench::new(fake());
    let before = b.settings.net_profiles.len();
    b.click("Nouveau profil", 0);
    b.click("Enregistrer", 0);
    let shown = b.texts();
    assert!(shown.contains("Donne un nom") && shown.contains("Masque de 1 à 30"), "{shown}");
    assert_eq!((b.settings.net_profiles.len(), b.saves), (before, 0));
    // Curseur dans le premier champ fautif : la frappe y arrive.
    b.frame(vec![egui::Event::Text("Atelier".into())]);
    b.click("Partir de la configuration actuelle", 0);
    b.click("Enregistrer", 0);
    assert_eq!(b.settings.net_profiles.last().unwrap().name, "Atelier");
    assert!(b.state.form.is_none() && b.saves == 1);
}

#[test]
fn profil_supprime_apres_confirmation() {
    let (mut b, _) = Bench::new(fake());
    let id = b.settings.net_profiles[0].id;
    b.state.deleting = Some(id);
    b.click("Annuler", 0);
    assert_eq!(b.settings.net_profiles.len(), 2);
    b.state.deleting = Some(id);
    b.click("Supprimer", 0);
    assert!(b.settings.net_profiles.iter().all(|p| p.id != id) && b.settings.net_profiles.len() == 1);
}

/// Windows peut mettre du temps à répondre : l'écran, lui, n'attend pas.
#[test]
fn lecture_lente_sans_bloquer() {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let backend = Arc::new(Fake { slow: Duration::from_secs(3), ..fake() });
    let state = NetState { backend: Some(backend), ..Default::default() };
    let mut b = Bench { ctx, state, settings: Settings::default(), saves: 0, demo: false };
    let start = Instant::now();
    assert!(b.texts().contains("Lecture des cartes"));
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
}

/// Hors démo, l'outil n'est jamais dessiné avec le vrai Windows dans un essai qui applique.
#[test]
#[should_panic(expected = "aucun essai ne règle une vraie carte")]
fn vrai_windows_interdit_dans_les_essais() {
    System.apply(&Request { card: Uuid::nil(), config: NetConfig::default() }, 0, &|_| {});
}

/// La carte relue a le dernier mot : si elle n'est pas revenue à son état d'avant, on garde de quoi la rétablir.
#[test]
fn retour_annonce_mais_carte_changee() {
    let (mut b, backend) = Bench::new(Fake { answer: Some(Outcome::Restored(Stage::Check)), ..fake() });
    backend.cards.lock().unwrap()[0].config.dns = vec![[9, 9, 9, 9].into()];
    b.apply("DHCP + DNS Google");
    assert!(b.state.result.as_ref().unwrap().1.contains("n'a pas pu être remise"));
    assert_eq!(b.previous(), Some(&NetConfig::default()));
}

/// Arrêt sans réponse claire, carte inchangée : rien à rétablir.
#[test]
fn arret_sans_changement() {
    let (mut b, _) = Bench::new(Fake { answer: Some(Outcome::Unknown(1)), ..fake() });
    b.apply("DHCP + DNS Google");
    assert!(b.state.result.as_ref().unwrap().1.contains("n'a pas changé"));
    assert_eq!(b.previous(), None);
}
