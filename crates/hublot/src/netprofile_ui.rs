//! Outil « Profils réseau » : choisir une carte, voir ses réglages, appliquer un profil, revenir en arrière.
//! Lecture et application tournent dans des fils ; l'interface ne fait que montrer où ils en sont.
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::lang::{self, tr, Lang};
use hublot_core::netprofile::{self as net, Card, Draft, Faults, Live, NetConfig, NetProfile, Outcome, Request, Tone};
use hublot_core::{applog, Settings};
use uuid::Uuid;

use crate::elevate::{Backend, Phase, System};
use crate::settings_ui::block;
use crate::theme::{self, ic, Palette};

/// Prise réseau.
pub const GLYPH: &str = "\u{E839}";
const SAVE: &str = "\u{E74E}";
const DELETE: &str = "\u{E74D}";

/// Hauteur d'une ligne de réglages : du texte, rien à cliquer.
const LINE: f32 = 18.0;
/// Relecture des cartes tant que l'outil est à l'écran.
const REFRESH_EVERY: Duration = Duration::from_secs(5);
/// Attente de l'adresse du DHCP après l'application : 40 relectures d'une demi-seconde.
const LEASE_READS: usize = 40;

/// Application à confirmer.
#[derive(Clone)]
struct Order {
    card: Uuid,
    /// Nom affiché du profil, ou « configuration précédente ».
    name: String,
    config: NetConfig,
    restoring: bool,
}

/// Application en cours.
struct Job {
    order: Order,
    before: NetConfig,
    /// « Configuration précédente » d'avant ce changement : à remettre si la carte n'a pas bougé.
    kept: Option<NetConfig>,
    phase: Arc<Mutex<Phase>>,
    done: Receiver<(Outcome, Option<Card>)>,
}

struct Form {
    draft: Draft,
    faults: Faults,
    /// Un premier enregistrement a été refusé : les messages suivent ensuite la saisie.
    tried: bool,
    /// Curseur à mettre dans le premier champ fautif.
    focus: bool,
}

#[derive(Default)]
pub struct NetState {
    backend: Option<Arc<dyn Backend>>,
    cards: Vec<Card>,
    error: Option<String>,
    reading: Option<Receiver<Result<Vec<Card>, String>>>,
    read_at: Option<Instant>,
    card: Option<Uuid>,
    form: Option<Form>,
    deleting: Option<Uuid>,
    confirm: Option<Order>,
    job: Option<Job>,
    result: Option<(Tone, String)>,
    /// Cartes laissées dans un état non voulu : leur configuration précédente reste la dernière bonne.
    adrift: Vec<Uuid>,
    /// Dernière image où l'outil a été dessiné.
    frame: u64,
}

/// Cartes fictives : rien n'est lu ni réglé sur le PC.
struct Demo;

impl Backend for Demo {
    fn cards(&self) -> Result<Vec<Card>, String> {
        Ok(crate::demo::cards())
    }

    fn apply(&self, _: &Request, _: isize, _: &dyn Fn(Phase)) -> Outcome {
        Outcome::Declined
    }
}

/// « 10.20.0.50/24 · passerelle 10.20.0.1 · DNS 1.1.1.1 »
fn summary(c: &NetConfig) -> String {
    let mut parts: Vec<String> = c.addresses.iter().map(|a| format!("{}/{}", a.ip, a.prefix)).collect();
    if c.dhcp() {
        parts.push(tr!("Adresse automatique").into());
    }
    parts.extend(c.gateway.map(|g| tr!("passerelle {}", g)));
    parts.push(match (c.dns.is_empty(), c.dhcp()) {
        (false, _) => tr!("DNS {}", net::list(&c.dns)),
        (true, true) => tr!("DNS automatiques").into(),
        (true, false) => tr!("sans DNS").into(),
    });
    parts.join(" · ")
}

/// Lit les cartes dans un fil.
fn read(backend: &Arc<dyn Backend>, ctx: &egui::Context) -> Receiver<Result<Vec<Card>, String>> {
    let (tx, rx) = channel();
    let (backend, ctx) = (backend.clone(), ctx.clone());
    std::thread::spawn(move || {
        let _ = tx.send(backend.cards());
        ctx.request_repaint();
    });
    rx
}

/// Applique, puis relit la carte jusqu'à ce qu'elle soit réglée et ait reçu son adresse.
fn work(backend: &dyn Backend, order: &Order, window: isize, phase: &dyn Fn(Phase)) -> (Outcome, Option<Card>) {
    let outcome = backend.apply(&Request { card: order.card, config: order.config.clone() }, window, phase);
    phase(Phase::Checking);
    let find = || backend.cards().ok()?.into_iter().find(|c| c.id == order.card);
    let mut card = find();
    if outcome == Outcome::Applied {
        for _ in 0..LEASE_READS {
            if card.as_ref().is_some_and(|c| net::settled(c, &order.config)) {
                break;
            }
            backend.pause();
            card = find();
        }
    }
    (outcome, card)
}

impl NetState {
    /// Fenêtre de confirmation à l'écran : elle passe au-dessus des sessions.
    pub fn modal_open(&self, ctx: &egui::Context) -> bool {
        (self.confirm.is_some() || self.deleting.is_some()) && self.frame + 1 >= ctx.cumulative_frame_nr()
    }

    /// Écrans fictifs, pour les captures et le contrôle d'affichage.
    pub fn show_example(&mut self, which: &str, settings: &Settings) {
        let cards = crate::demo::cards();
        let Some(p) = settings.net_profiles.first() else { return };
        match which {
            "reseau-modifier" => {
                let draft = Draft { gateway: "10.99.0.1".into(), ..Draft::from_profile(p) };
                let faults = draft.read(&settings.net_profiles).err().map(|f| *f).unwrap_or_default();
                self.form = Some(Form { draft, faults, tried: true, focus: false });
            }
            "reseau-confirmer" => self.confirm = Some(order(&cards[0], p)),
            "reseau-supprimer" => self.deleting = Some(p.id),
            "reseau-resultat" => {
                let c = &p.config;
                let live = Live {
                    addresses: c.addresses.clone(),
                    gateways: c.gateway.into_iter().collect(),
                    dns: c.dns.clone(),
                    ..Default::default()
                };
                let after = Card { config: c.clone(), live, ..cards[0].clone() };
                self.result = Some(net::report(Outcome::Applied, &p.name, c, &cards[0].config, Some(&after)));
                self.card = Some(after.id);
                self.cards = vec![after, cards[1].clone()];
            }
            _ => {}
        }
    }

    /// Dessine l'outil ; `true` si le carnet est à enregistrer.
    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &mut Settings, demo: bool) -> bool {
        let ctx = ui.ctx().clone();
        self.frame = ctx.cumulative_frame_nr();
        let mut save = self.poll(&ctx, settings, demo);
        self.card_block(ui, p, settings);
        if self.form.is_some() {
            save |= self.form_block(ui, p, settings);
        } else {
            save |= self.list_block(ui, p, settings);
        }
        save |= self.confirm_ui(&ctx, p, settings, demo);
        save |= self.delete_ui(&ctx, p, settings);
        save
    }

    /// Relève ce que les fils ont fini, et relance une lecture au besoin.
    fn poll(&mut self, ctx: &egui::Context, settings: &mut Settings, demo: bool) -> bool {
        let backend = self.backend.get_or_insert_with(|| if demo { Arc::new(Demo) } else { Arc::new(System) }).clone();
        let mut save = false;
        if let Some(done) = self.job.as_ref().map(|j| j.done.try_recv()) {
            use std::sync::mpsc::TryRecvError::*;
            match done {
                Ok((outcome, card)) => save = self.finish(outcome, card, settings),
                // Le fil s'est arrêté sans réponse : la carte relue fera foi.
                Err(Disconnected) => save = self.finish(Outcome::Late, None, settings),
                Err(Empty) => {}
            }
        }
        if demo {
            // Rien à attendre : les cartes sont en mémoire.
            if self.cards.is_empty() {
                self.took(backend.cards());
            }
            return save;
        }
        if let Some(cards) = self.reading.as_ref().and_then(|r| r.try_recv().ok()) {
            self.took(cards);
        }
        if self.reading.is_none() && self.job.is_none() {
            match self.read_at.map(|t| t.elapsed()) {
                Some(age) if age < REFRESH_EVERY => ctx.request_repaint_after(REFRESH_EVERY - age),
                _ => self.reading = Some(read(&backend, ctx)),
            }
        }
        save
    }

    fn took(&mut self, cards: Result<Vec<Card>, String>) {
        (self.reading, self.read_at) = (None, Some(Instant::now()));
        match cards {
            Ok(cards) => (self.cards, self.error) = (cards, None),
            Err(e) => self.error = Some(e),
        }
        if self.current().is_none() && self.job.is_none() {
            self.card = self.cards.first().map(|c| c.id);
        }
    }

    fn current(&self) -> Option<&Card> {
        self.cards.iter().find(|c| Some(c.id) == self.card)
    }

    fn card_block(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &Settings) {
        block(ui, p, tr!("Carte réseau"), tr!("La carte à régler, et ce qu'elle utilise en ce moment. Adresses IPv4 seulement."), |ui| {
            if let Some(e) = &self.error {
                theme::error_text(ui, e);
            }
            if self.cards.is_empty() {
                if self.read_at.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(tr!("Lecture des cartes…")).color(p.muted));
                    });
                } else if self.error.is_none() {
                    ui.label(tr!("Aucune carte Ethernet ou Wi-Fi active sur ce PC."));
                }
                return;
            }
            let state = |c: &Card| if c.connected { tr!("branchée") } else { tr!("débranchée") };
            let title = |c: &Card| format!("{} ({})", c.name, state(c));
            let chosen = self.current().map_or_else(|| tr!("Choisis une carte").into(), title);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 40.0).clamp(140.0, 380.0);
                ui.add_enabled_ui(self.job.is_none(), |ui| {
                    let list = egui::ComboBox::from_id_salt("carte-reseau").selected_text(chosen).width(width).truncate();
                    let r = list.show_ui(ui, |ui| {
                        for c in &self.cards {
                            if ui.selectable_label(Some(c.id) == self.card, title(c)).on_hover_text(&c.description).clicked() {
                                (self.card, self.result) = (Some(c.id), None);
                            }
                        }
                    });
                    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr!("Carte réseau")));
                });
                if theme::ghost_icon(ui, ic::REFRESH, tr!("Relire les cartes")).clicked() {
                    self.read_at = None;
                }
            });
            if let Some(c) = self.current() {
                ui.label(RichText::new(&c.description).small().color(p.muted));
                ui.add_space(theme::SPACE_M);
                details(ui, p, c);
            }
            self.status(ui, p);
            self.restore_button(ui, p, settings);
        });
    }

    /// Ce qui se passe, ou ce qui vient de se passer.
    fn status(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if let Some(job) = &self.job {
            let text = match *job.phase.lock().unwrap() {
                Phase::Asking => tr!("Windows demande une autorisation. Si tu ne vois pas sa fenêtre, regarde la barre des tâches."),
                Phase::Applying => tr!("Windows règle la carte… Cela prend quelques secondes."),
                Phase::Checking => tr!("Relecture de la carte, le temps qu'elle retrouve le réseau…"),
            };
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                ui.spinner();
                theme::wrapped(ui, |ui| _ = ui.label(text));
            });
        } else if let Some((tone, text)) = &self.result {
            let (glyph, color) = match tone {
                Tone::Good => (ic::CHECK, p.ok),
                Tone::Warn => (ic::INFO, p.warn),
                Tone::Bad => (ic::WARNING, p.danger),
            };
            let mut close = false;
            ui.add_space(theme::SPACE_ML);
            egui::Frame::new()
                .fill(p.raised)
                .stroke(Stroke::new(1.0, color))
                .corner_radius(CornerRadius::same(theme::RADIUS))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        close = theme::ghost_icon(ui, ic::CLOSE, tr!("Masquer ce message")).clicked();
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                            ui.label(theme::icon(glyph, 14.0).color(color));
                            ui.add(egui::Label::new(text).wrap());
                        });
                    });
                });
            if close {
                self.result = None;
            }
        }
    }

    fn restore_button(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &Settings) {
        let Some(card) = self.current() else { return };
        let Some(previous) = settings.net_previous.get(&card.id.to_string()).filter(|c| !card.set_to(c)) else { return };
        let usable = net::check(previous).is_ok();
        let order = Order { card: card.id, name: tr!("Configuration précédente").into(), config: previous.clone(), restoring: true };
        ui.add_space(theme::SPACE_ML);
        let clicked = ui
            .add_enabled_ui(usable && self.job.is_none(), |ui| {
                theme::icon_button(ui, ic::BACKUP, tr!("Rétablir la configuration précédente"))
            })
            .inner
            .clicked();
        let text = if usable {
            tr!("Avant : {}", summary(previous))
        } else {
            tr!("Hublot ne sait pas remettre ces réglages : {}", summary(previous))
        };
        ui.add(egui::Label::new(RichText::new(text).small().color(p.muted)).wrap());
        if clicked {
            self.confirm = Some(order);
        }
    }

    fn list_block(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &mut Settings) -> bool {
        let mut save = false;
        block(
            ui,
            p,
            tr!("Profils"),
            tr!("Choisis un profil et applique-le à la carte ci-dessus. Tu vois l'avant et l'après avant de confirmer."),
            |ui| {
                let profiles: Vec<NetProfile> = net::provided().into_iter().chain(settings.net_profiles.iter().cloned()).collect();
                for (i, profile) in profiles.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    save |= self.row(ui, p, profile, settings);
                }
                ui.add_space(theme::SPACE_ML);
                if theme::icon_button(ui, ic::ADD, tr!("Nouveau profil")).clicked() {
                    self.edit(Draft { fixed: true, ..Default::default() });
                }
            },
        );
        save
    }

    fn row(&mut self, ui: &mut egui::Ui, p: &Palette, profile: &NetProfile, settings: &mut Settings) -> bool {
        let mut save = false;
        let name = profile.title();
        let size = egui::vec2(ui.available_width(), 40.0);
        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let card = self.current();
            if card.is_some_and(|c| c.set_to(&profile.config)) {
                ui.label(RichText::new(tr!("En service")).color(p.ok));
                ui.label(theme::icon(ic::CHECK, 13.0).color(p.ok));
            } else {
                let order = card.map(|c| order(c, profile));
                let r =
                    ui.add_enabled_ui(order.is_some() && self.job.is_none(), |ui| theme::icon_button(ui, ic::PLAY, tr!("Appliquer"))).inner;
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, r.enabled(), tr!("Appliquer « {} »", name)));
                if r.clicked() {
                    self.confirm = order;
                }
            }
            if !net::is_provided(profile.id) {
                if theme::ghost_icon(ui, DELETE, tr!("Supprimer ce profil")).clicked() {
                    self.deleting = Some(profile.id);
                }
                if theme::ghost_icon(ui, ic::EDIT, tr!("Modifier ce profil")).clicked() {
                    self.edit(Draft::from_profile(profile));
                }
            }
            if theme::ghost_icon(ui, ic::DUPLICATE, tr!("Dupliquer ce profil")).clicked() {
                let copy = net::duplicate(&settings.net_profiles, profile);
                save = net::store(&mut settings.net_profiles, copy);
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(RichText::new(name).family(theme::semibold())).truncate());
                ui.add(egui::Label::new(RichText::new(summary(&profile.config)).small().color(p.muted)).truncate());
            });
        });
        save
    }

    fn edit(&mut self, draft: Draft) {
        self.form = Some(Form { draft, faults: Faults::default(), tried: false, focus: false });
    }

    fn form_block(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &mut Settings) -> bool {
        let card = self.current().cloned();
        let Some(form) = &mut self.form else { return false };
        let (mut save, mut close) = (false, false);
        let title = if form.draft.id.is_some() { tr!("Modifier le profil") } else { tr!("Nouveau profil") };
        block(ui, p, title, tr!("Un profil sert sur n'importe quelle carte. L'enregistrer ne change rien à la carte."), |ui| {
            let from =
                ui.add_enabled_ui(card.is_some(), |ui| theme::icon_button(ui, ic::IMPORT, tr!("Partir de la configuration actuelle")));
            if let (true, Some(c)) = (from.inner.on_hover_text(tr!("Reprend les réglages de la carte choisie au-dessus")).clicked(), &card)
            {
                form.draft.fill_from(c);
            }
            ui.add_space(theme::SPACE_ML);
            let Form { draft: d, faults: f, focus, .. } = form;
            field(ui, p, tr!("Nom"), &mut d.name, tr!("Bureau de Dunkerque"), &f.name, focus);
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut d.fixed, false, tr!("Adresse automatique (DHCP)"));
                ui.radio_value(&mut d.fixed, true, tr!("Adresse fixe"));
            });
            ui.add_space(theme::SPACE_ML);
            if d.fixed {
                field(ui, p, tr!("Adresse IP"), &mut d.ip, "192.168.1.50", &f.ip, focus);
                field(ui, p, tr!("Masque"), &mut d.mask, tr!("255.255.255.0 ou /24"), &f.mask, focus);
                field(ui, p, tr!("Passerelle (facultative)"), &mut d.gateway, "192.168.1.1", &f.gateway, focus);
            }
            let hint = if d.fixed { tr!("vide : aucun") } else { tr!("vide : donné par le DHCP") };
            field(ui, p, tr!("DNS 1 (facultatif)"), &mut d.dns[0], hint, &f.dns[0], focus);
            field(ui, p, tr!("DNS 2 (facultatif)"), &mut d.dns[1], "", &f.dns[1], focus);
            let read = form.draft.read(&settings.net_profiles);
            if form.tried {
                form.faults = read.as_ref().err().map(|f| (**f).clone()).unwrap_or_default();
            }
            ui.horizontal(|ui| {
                if theme::primary_button(ui, SAVE, tr!("Enregistrer")).clicked() {
                    match read {
                        Ok(profile) => {
                            save = net::store(&mut settings.net_profiles, profile);
                            close = true;
                        }
                        Err(faults) => (form.faults, form.tried, form.focus) = (*faults, true, true),
                    }
                }
                close |= ui.add(egui::Button::new(tr!("Annuler")).min_size(egui::vec2(0.0, 32.0))).clicked();
            });
        });
        if close {
            self.form = None;
        }
        save
    }

    fn confirm_ui(&mut self, ctx: &egui::Context, p: &Palette, settings: &mut Settings, demo: bool) -> bool {
        let Some(order) = self.confirm.clone() else { return false };
        let card = self.cards.iter().find(|c| c.id == order.card).cloned();
        let elevated = self.backend.as_ref().is_some_and(|b| b.elevated());
        let screen = ctx.content_rect().size();
        let (mut go, mut stay) = (false, false);
        let resp = egui::Modal::new(egui::Id::unique("reseau-confirmer")).show(ctx, |ui| {
            ui.set_width((screen.x - 64.0).min(620.0));
            let title = if order.restoring { tr!("Rétablir la configuration précédente ?").into() } else { tr!("Appliquer « {} » ?", order.name) };
            ui.add(egui::Label::new(RichText::new(title).heading()).wrap());
            let Some(card) = &card else {
                ui.add_space(theme::SPACE_M);
                ui.label(tr!("Cette carte n'est plus là. Rebranche-la, ou choisis-en une autre."));
                ui.add_space(theme::SPACE_ML);
                stay = ui.button(tr!("Fermer")).clicked();
                return;
            };
            ui.add(egui::Label::new(RichText::new(tr!("Carte : {}", card.name)).color(p.muted)).wrap());
            ui.add_space(theme::SPACE_M);
            let rows = net::compare(card, &order.config);
            let same = card.set_to(&order.config);
            let height = (screen.y - 160.0).clamp(120.0, 480.0);
            egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                table(ui, p, &rows);
                ui.add_space(theme::SPACE_ML);
                if same {
                    ui.label(tr!("La carte est déjà réglée ainsi : il n'y a rien à appliquer."));
                    return;
                }
                for w in net::warnings(card, &self.cards, &order.config) {
                    note(ui, ic::WARNING, p.warn, &w);
                }
                note(ui, ic::WARNING, p.warn, tr!("Le réseau peut s'arrêter un instant : les sessions ouvertes et le VPN peuvent couper."));
                let rights = if elevated {
                    tr!("Hublot a déjà les droits d'administrateur : Windows ne demandera rien.")
                } else {
                    tr!("Windows va demander l'autorisation d'un administrateur. Sur un compte sans droits, il faut saisir un compte administrateur.")
                };
                note(ui, ic::INFO, p.muted, rights);
                if demo {
                    note(ui, ic::INFO, p.accent, tr!("Mode démo : les cartes sont fictives, rien ne peut être appliqué."));
                }
            });
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let label = if order.restoring { tr!("Rétablir") } else { tr!("Appliquer") };
                let ready = !demo && !same && self.job.is_none();
                go = ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, ic::CHECK, label)).inner.clicked();
                stay = ui.add(egui::Button::new(tr!("Annuler")).min_size(egui::vec2(0.0, 32.0))).clicked();
            });
        });
        if go || stay || resp.should_close() {
            self.confirm = None;
        }
        match card {
            Some(card) if go => {
                self.launch(ctx, order, card, settings);
                true
            }
            _ => false,
        }
    }

    /// Garde la configuration actuelle dans le carnet, puis applique dans un fil.
    fn launch(&mut self, ctx: &egui::Context, order: Order, card: Card, settings: &mut Settings) {
        let Some(backend) = self.backend.clone() else { return };
        // Gardée avant de commencer : même si Hublot s'arrête en route, elle est là.
        let key = card.id.to_string();
        let good = settings.net_previous.get(&key).filter(|_| self.adrift.contains(&card.id)).cloned();
        let kept = good.or_else(|| settings.net_previous.insert(key, card.config.clone()));
        applog::info(&format!("Profil réseau « {} » demandé sur la carte « {} »", order.name, card.name));
        // SAFETY : simple appel Win32, depuis le fil de l'interface.
        let window = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() }.0 as isize;
        let phase = Arc::new(Mutex::new(Phase::Applying));
        let (tx, done) = channel();
        let (ctx, shared, todo) = (ctx.clone(), phase.clone(), order.clone());
        std::thread::spawn(move || {
            let tell = |now| {
                *shared.lock().unwrap() = now;
                ctx.request_repaint();
            };
            let _ = tx.send(work(&*backend, &todo, window, &tell));
            ctx.request_repaint();
        });
        self.result = None;
        self.job = Some(Job { order, before: card.config, kept, phase, done });
    }

    fn finish(&mut self, outcome: Outcome, card: Option<Card>, settings: &mut Settings) -> bool {
        let Some(job) = self.job.take() else { return false };
        let report = || net::report(outcome, &job.order.name, &job.order.config, &job.before, card.as_ref());
        // Le journal technique reste en français.
        let (tone, line) = lang::with(Lang::Fr, report);
        let line = format!("Profil réseau : {line} [{outcome:?}]");
        match tone {
            Tone::Good => applog::info(&line),
            Tone::Warn => applog::warn(&line),
            Tone::Bad => applog::error(&line),
        }
        self.result = Some(report());
        // Relit toutes les cartes tout de suite.
        (self.reading, self.read_at) = (None, None);
        if let Some(c) = &card {
            self.cards.iter_mut().filter(|x| x.id == c.id).for_each(|x| *x = c.clone());
        }
        // Après un délai dépassé, le programme élevé peut encore finir : on ne se fie pas à la relecture.
        let moved = match &card {
            Some(c) if outcome != Outcome::Late => c.config != job.before,
            _ => outcome.may_have_changed(),
        };
        let key = job.order.card.to_string();
        if moved {
            self.adrift.retain(|id| *id != job.order.card);
            if outcome == Outcome::Applied {
                return false;
            }
            self.adrift.push(job.order.card);
            // Un retour raté : la configuration à remettre reste proposée.
            return match job.kept {
                Some(old) if job.order.restoring => settings.net_previous.insert(key, old).is_some(),
                _ => false,
            };
        }
        match job.kept {
            Some(old) => settings.net_previous.insert(key, old),
            None => settings.net_previous.remove(&key),
        };
        true
    }

    fn delete_ui(&mut self, ctx: &egui::Context, p: &Palette, settings: &mut Settings) -> bool {
        let Some(id) = self.deleting else { return false };
        let Some(name) = settings.net_profiles.iter().find(|x| x.id == id).map(|x| x.name.clone()) else {
            self.deleting = None;
            return false;
        };
        let (mut go, mut stay) = (false, false);
        let resp = egui::Modal::new(egui::Id::unique("reseau-supprimer")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.add(egui::Label::new(RichText::new(tr!("Supprimer « {} » ?", name)).heading()).wrap());
            ui.add_space(theme::SPACE_S);
            let text = tr!("Le profil est retiré du carnet. Les cartes déjà réglées avec lui ne changent pas.");
            ui.add(egui::Label::new(RichText::new(text).color(p.muted)).wrap());
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let b = egui::Button::new(RichText::new(tr!("Supprimer")).color(p.on_accent)).fill(p.danger);
                go = ui.add(b.min_size(egui::vec2(0.0, 32.0))).clicked();
                stay = ui.add(egui::Button::new(tr!("Annuler")).min_size(egui::vec2(0.0, 32.0))).clicked();
            });
        });
        if go || stay || resp.should_close() {
            self.deleting = None;
        }
        go && net::remove(&mut settings.net_profiles, id)
    }
}

fn order(card: &Card, p: &NetProfile) -> Order {
    Order { card: card.id, name: p.title().into(), config: p.config.clone(), restoring: false }
}

/// Réglages actuels de la carte.
fn details(ui: &mut egui::Ui, p: &Palette, card: &Card) {
    egui::Grid::new("carte-reglages").num_columns(2).min_row_height(LINE).spacing([24.0, 8.0]).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = LINE;
        for (i, (label, value)) in net::describe(card).into_iter().enumerate() {
            ui.label(RichText::new(tr(label)).color(p.muted));
            // La première ligne est une phrase, les autres des adresses.
            theme::wrapped(ui, |ui| _ = if i == 0 { ui.label(value) } else { ui.monospace(value) });
            ui.end_row();
        }
    });
    if !card.exact || card.metric {
        ui.add_space(theme::SPACE_S);
        let text = tr!("Cette carte a aussi des réglages particuliers que Hublot ne montre pas.");
        ui.add(egui::Label::new(RichText::new(text).small().color(p.warn)).wrap());
    }
}

/// L'avant et l'après, côte à côte ; ce qui change est en gras, marqué d'une flèche.
fn table(ui: &mut egui::Ui, p: &Palette, rows: &[net::Row]) {
    let width = ((ui.available_width() - 96.0 - 40.0) / 2.0).max(120.0);
    let cell = |ui: &mut egui::Ui, text: RichText| {
        ui.scope(|ui| {
            ui.set_width(width);
            ui.add(egui::Label::new(text).wrap());
        });
    };
    egui::Grid::new("avant-apres").num_columns(3).min_col_width(96.0).min_row_height(LINE).spacing([16.0, 8.0]).show(ui, |ui| {
        ui.label("");
        cell(ui, RichText::new(tr!("Maintenant")).small().color(p.muted));
        cell(ui, RichText::new(tr!("Après")).small().color(p.muted));
        ui.end_row();
        for r in rows {
            ui.label(RichText::new(tr(r.label)).color(p.muted));
            cell(ui, RichText::new(&r.before).color(if r.changed { p.text } else { p.muted }));
            let after =
                if r.changed { RichText::new(format!("→ {}", r.after)).strong() } else { RichText::new(tr!("inchangé")).color(p.muted) };
            cell(ui, after);
            ui.end_row();
        }
    });
}

fn note(ui: &mut egui::Ui, glyph: &str, color: egui::Color32, text: &str) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            // Les icônes sont dessinées plus haut que le texte.
            ui.add_space(3.0);
            ui.label(theme::icon(glyph, 14.0).color(color));
        });
        ui.add(egui::Label::new(text).wrap());
    });
    ui.add_space(theme::SPACE_S);
}

/// Champ étiqueté, et son message juste en dessous.
fn field(ui: &mut egui::Ui, p: &Palette, label: &str, value: &mut String, hint: &str, fault: &Option<String>, focus: &mut bool) {
    let label = ui.label(label);
    let width = ui.available_width().clamp(140.0, 380.0);
    let r = ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(width)).labelled_by(label.id);
    if let Some(why) = fault {
        if std::mem::take(focus) {
            r.request_focus();
        }
        ui.painter().rect_stroke(r.rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, p.danger), egui::StrokeKind::Inside);
        ui.add(egui::Label::new(RichText::new(why).small().color(p.danger)).wrap());
    }
    ui.add_space(theme::SPACE_M);
}

#[cfg(test)]
mod tests;
