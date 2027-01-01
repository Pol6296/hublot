//! Onglet « Santé » d'une iLO ou d'une iDRAC : un relevé à la demande, dans un fil à part.
//! Rien n'est relu sans un geste de l'utilisateur.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};
use hublot_core::hyper::{Error, Request, Response, Transport};
use hublot_core::overview::age;
use hublot_core::redfish::{Component, Condition, Redfish, Report, Temperature};
use hublot_core::{Entry, WebKind};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::backup_ui::now_unix;
use crate::hyper_ui::{base, door, Door, HyperAction, State};
use crate::theme::{self, ic, Palette};

/// Une carte de gestion répond lentement, surtout pour ses disques.
const TIMEOUT_MS: i32 = 30_000;
/// Première colonne : état d'un composant ou intitulé.
const FIRST_W: f32 = 130.0;
const GAUGE: egui::Vec2 = egui::vec2(80.0, 4.0);

/// Onglet fermé : plus rien n'est lu, seule la fermeture de la session part encore.
struct WhileOpen {
    http: Box<dyn Transport>,
    tab: Weak<()>,
}

impl Transport for WhileOpen {
    fn send(&self, r: &Request) -> Result<Response, Error> {
        if r.method != "DELETE" && self.tab.strong_count() == 0 {
            return Err(Error::Timeout);
        }
        self.http.send(r)
    }

    fn thumbprint(&self) -> Option<String> {
        self.http.thumbprint()
    }
}

/// Relevés en cours, onglets fermés compris.
static READING: AtomicUsize = AtomicUsize::new(0);

struct Counted;

impl Drop for Counted {
    fn drop(&mut self) {
        READING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Attend, `max` au plus, que les relevés arrêtés aient fermé leur session sur la carte :
/// elle n'en accepte que quelques-unes.
pub fn wait_sessions(max: Duration) {
    let until = Instant::now() + max;
    while READING.load(Ordering::SeqCst) > 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub struct HealthHost {
    entry: Entry,
    password: Zeroizing<String>,
    rx: Receiver<Result<Report, Error>>,
    /// Compté par le fil de lecture : il s'arrête quand l'onglet n'existe plus.
    open: Arc<()>,
    /// `Ready` : `data` est rempli.
    state: State,
    /// Dernier relevé réussi et sa date.
    data: Option<(u64, Report)>,
    /// Un relevé est en cours.
    reading: bool,
    /// Dernier relevé en échec : ce qui est affiché date.
    stale: Option<String>,
    demo: bool,
}

impl HealthHost {
    pub fn new(ctx: &egui::Context, entry: Entry, password: Option<Zeroizing<String>>) -> Self {
        let mut h = Self::idle(entry, password.unwrap_or_default());
        if h.password.is_empty() || h.entry.username.trim().is_empty() {
            h.state = State::Login(String::new());
        } else {
            h.start(ctx);
        }
        h
    }

    fn idle(entry: Entry, password: Zeroizing<String>) -> Self {
        Self {
            entry,
            password,
            rx: channel().1,
            open: Default::default(),
            state: State::Connecting,
            data: None,
            reading: false,
            stale: None,
            demo: false,
        }
    }

    /// Serveur fictif, sans aucun appel réseau.
    pub fn demo(entry: Entry) -> Self {
        let report = demo_report(entry.web_kind);
        let mut h = Self::idle(entry, Default::default());
        (h.data, h.state, h.demo) = (Some((now_unix(), report)), State::Ready, true);
        h
    }

    pub fn entry_id(&self) -> Uuid {
        self.entry.id
    }

    pub fn connecting(&self) -> bool {
        self.reading
    }

    /// Certificat accepté : enregistré par l'application, puis nouvelle tentative.
    pub fn trust(&mut self, ctx: &egui::Context, sha: &str) {
        self.entry.cert_sha256 = Some(sha.to_string());
        self.start(ctx);
    }

    fn start(&mut self, ctx: &egui::Context) {
        let base = base(&self.entry);
        if !base.starts_with("https://") {
            self.state = State::Failed(tr!("La santé ne se lit qu'en HTTPS : change l'adresse ou le port de la fiche").into());
            return;
        }
        match crate::http::WinHttp::new(&base, self.entry.cert_sha256.as_deref(), TIMEOUT_MS, Default::default()) {
            Ok(http) => self.run(ctx, Box::new(http)),
            Err(e) => self.state = State::Failed(e.to_string()),
        }
    }

    fn run(&mut self, ctx: &egui::Context, http: Box<dyn Transport>) {
        let (tx, rx) = channel();
        (self.rx, self.reading) = (rx, true);
        self.state = if self.data.is_some() { State::Ready } else { State::Connecting };
        let http = WhileOpen { http, tab: Arc::downgrade(&self.open) };
        let mut client = Redfish::new(&self.entry.full_username(), self.password.clone(), Box::new(http));
        let ctx = ctx.clone();
        READING.fetch_add(1, Ordering::SeqCst);
        let counted = Counted;
        std::thread::spawn(move || {
            let read = client.read();
            drop(counted);
            let _ = tx.send(read);
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, out: &mut Vec<HyperAction>) {
        let Ok(read) = self.rx.try_recv() else { return };
        self.reading = false;
        match read {
            Ok(r) => {
                out.push(HyperAction::Reading(Ok((&r).into())));
                (self.data, self.stale, self.state) = (Some((now_unix(), r)), None, State::Ready);
            }
            Err(e) => {
                out.push(HyperAction::Reading(Err(e.to_string())));
                self.state = match e {
                    Error::Certificate(sha) => State::Certificate(sha, false),
                    Error::CertificateChanged(sha) => State::Certificate(sha, true),
                    Error::Login(_) => {
                        // Un champ encore plein ferait taper le nouveau à la suite.
                        self.password = Default::default();
                        State::Login(e.to_string())
                    }
                    e if self.data.is_some() => {
                        self.stale = Some(e.to_string());
                        State::Ready
                    }
                    e => State::Failed(e.to_string()),
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette) -> Vec<HyperAction> {
        let mut out = Vec::new();
        self.poll(&mut out);
        let ready = matches!(self.state, State::Ready);
        let Some((at, report)) = self.data.as_ref().filter(|_| ready) else {
            match door(ui, p, &self.state, &mut self.entry, &mut self.password, &mut Default::default()) {
                Some(Door::Trust(sha)) => out.push(HyperAction::Trust(sha)),
                Some(Door::Restart) => self.start(&ui.ctx().clone()),
                Some(Door::Code) | None => {}
            }
            return out;
        };
        // L'âge affiché est à la minute près.
        ui.ctx().request_repaint_after(Duration::from_secs(60));
        ui.set_max_width(ui.available_width().min(crate::settings_ui::PAGE_W));
        let mut again = false;
        ui.label(RichText::new(tr!("Santé de {}", self.entry.name)).heading());
        ui.add_space(theme::SPACE_S);
        ui.horizontal_wrapped(|ui| {
            ui.label(tr!("État global :"));
            ui.label(RichText::new(report.overall.label()).strong().color(color(p, report.overall)));
            ui.add_space(theme::SPACE_M);
            ui.label(RichText::new(tr!("Relevé {}", age(now_unix(), *at))).color(p.muted));
        });
        ui.add_space(theme::SPACE_M);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!self.reading, |ui| again = theme::icon_button(ui, ic::REFRESH, tr!("Relever à nouveau")).clicked());
            if self.reading {
                ui.spinner();
                ui.label(RichText::new(tr!("Lecture en cours…")).color(p.muted));
            }
        });
        if let Some(why) = &self.stale {
            theme::error_text(ui, tr!("Non actualisé : {why}", why = why));
        }
        ui.add_space(theme::SPACE_M);
        for (title, value) in
            [(tr!("Modèle"), &report.model), (tr!("Numéro de série"), &report.serial), (tr!("Micrologiciel"), &report.firmware)]
        {
            identity(ui, p, title, value, &mut out);
        }
        if !report.missing.is_empty() {
            ui.add_space(theme::SPACE_M);
            ui.label(RichText::new(tr!("Relevé incomplet")).strong().color(p.warn));
            for m in &report.missing {
                ui.add(egui::Label::new(RichText::new(m).color(p.warn)).wrap());
            }
        }
        for (title, rows) in families(report) {
            family(ui, p, title, &rows);
        }
        if again && self.demo {
            out.push(HyperAction::Ok(tr!("Démo : action simulée").into()));
        } else if again {
            self.start(&ui.ctx().clone());
        }
        out
    }
}

/// Composant et part de son seuil de température atteinte.
type Row<'a> = (&'a Component, Option<f32>);

/// Familles et composants, les problèmes toujours en premier.
fn families(r: &Report) -> Vec<(&'static str, Vec<Row<'_>>)> {
    fn plain(list: &[Component]) -> Vec<Row<'_>> {
        list.iter().map(|c| (c, None)).collect()
    }
    let gauge = |t: &Temperature| Some((t.celsius? / t.critical.or(t.warning)?).clamp(0.0, 1.0) as f32);
    let mut out = vec![
        (tr!("Disques"), plain(&r.disks)),
        (tr!("RAID"), plain(&r.volumes)),
        (tr!("Alimentations"), plain(&r.power)),
        (tr!("Ventilateurs"), plain(&r.fans)),
        (tr!("Températures"), r.temperatures.iter().map(|t| (&t.part, gauge(t))).collect()),
        (tr!("Mémoire"), plain(&r.memory)),
    ];
    for (_, rows) in &mut out {
        rows.sort_by_key(|(c, _)| c.state);
    }
    out.sort_by_key(|(_, rows)| rows.first().map_or(Condition::Unknown, |(c, _)| c.state.min(Condition::Unknown)));
    out
}

fn identity(ui: &mut egui::Ui, p: &Palette, title: &str, value: &str, out: &mut Vec<HyperAction>) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        first(ui, title, p.muted);
        if value.is_empty() {
            ui.label(RichText::new(Condition::Unknown.label()).color(p.muted));
            return;
        }
        if theme::ghost_icon(ui, ic::COPY, &tr!("Copier : {}", title)).clicked() {
            out.push(HyperAction::Copy(value.to_string()));
        }
        ui.add(egui::Label::new(value).wrap());
    });
}

fn first(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.allocate_ui_with_layout(egui::vec2(FIRST_W, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(FIRST_W);
        ui.add(egui::Label::new(RichText::new(text).color(color)).truncate());
    });
}

fn family(ui: &mut egui::Ui, p: &Palette, title: &str, rows: &[Row]) {
    ui.add_space(theme::SPACE_L);
    ui.label(RichText::new(title).size(15.0).family(theme::semibold()));
    ui.add_space(theme::SPACE_S);
    if rows.is_empty() {
        ui.label(RichText::new(Condition::Unknown.label()).color(p.muted));
    }
    for (c, gauge) in rows {
        ui.horizontal_top(|ui| {
            // Hauteur d'une ligne de texte : l'état et le nom restent alignés.
            ui.spacing_mut().interact_size.y = 20.0;
            first(ui, c.state.label(), color(p, c.state));
            theme::wrapped(ui, |ui| {
                ui.label(if c.name.is_empty() { tr!("Sans nom") } else { &c.name });
                if let Some(part) = gauge {
                    let (rect, _) = ui.allocate_exact_size(GAUGE, egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, p.border);
                    let full = egui::Rect::from_min_size(rect.min, egui::vec2(GAUGE.x * part, GAUGE.y));
                    ui.painter().rect_filled(full, 2.0, color(p, c.state));
                }
                ui.label(RichText::new(&c.detail).color(p.muted));
            });
        });
    }
}

fn color(p: &Palette, c: Condition) -> Color32 {
    match c {
        Condition::Failed => p.danger,
        Condition::Warning => p.warn,
        Condition::Good => p.ok,
        Condition::Unknown | Condition::Absent => p.muted,
    }
}

/// Serveur fictif : un disque en panne, son volume dégradé, une alimentation absente.
fn demo_report(kind: WebKind) -> Report {
    use Condition::*;
    let part = |name: &str, state, detail: &str| Component { name: name.into(), state, detail: detail.into() };
    let heat = |name: &str, celsius: f64, critical: f64| Temperature {
        part: part(name, Good, &tr!("{} °C, critique à {} °C", celsius, critical)),
        celsius: Some(celsius),
        warning: None,
        critical: Some(critical),
    };
    let (model, firmware) = match kind {
        WebKind::Idrac => ("PowerEdge R740", "6.10.30.00"),
        _ => ("ProLiant DL380 Gen10", "iLO 5 v2.72"),
    };
    let disk = |n: u32, state| part(&tr!("Disque {}", n), state, &tr!("{} Go, SAS, série FICTIF-D{n}", 600, n = n));
    Report {
        overall: Failed,
        model: model.into(),
        serial: "FICTIF1234".into(),
        firmware: firmware.into(),
        power: vec![part(&tr!("Alimentation {}", 1), Good, "212 W, 231 V"), part(&tr!("Alimentation {}", 2), Absent, "")],
        fans: (1..=4).map(|n| part(&tr!("Ventilateur {}", n), Good, &hublot_core::lang::percent(23.0 + f64::from(n)))).collect(),
        temperatures: vec![heat("CPU 1", 54.0, 90.0), heat("CPU 2", 51.0, 90.0), heat("Inlet", 24.0, 42.0)],
        disks: vec![disk(1, Good), disk(2, Good), disk(3, Failed), disk(4, Unknown)],
        volumes: vec![part("Smart Array P408i-a", Good, ""), part(&tr!("Volume {}", 1), Warning, "RAID 5")],
        memory: (1..=2).map(|n| part(&format!("DIMM {n}"), Good, "DDR4, 2933 MHz")).collect(),
        missing: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hublot_core::overview::Content;
    use std::sync::Mutex;
    use std::time::Instant;

    type Reply = Box<dyn FnMut(&Request) -> Result<Response, Error> + Send>;

    /// Carte fictive en mémoire : réponses prévues, demandes gardées.
    #[derive(Clone)]
    struct Fake {
        calls: Arc<Mutex<Vec<String>>>,
        reply: Arc<Mutex<Reply>>,
    }

    impl Fake {
        fn new(f: impl FnMut(&Request) -> Result<Response, Error> + Send + 'static) -> Self {
            Self { calls: Default::default(), reply: Arc::new(Mutex::new(Box::new(f))) }
        }
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Transport for Fake {
        fn send(&self, r: &Request) -> Result<Response, Error> {
            self.calls.lock().unwrap().push(format!("{} {}", r.method, r.path));
            (self.reply.lock().unwrap())(r)
        }
        fn thumbprint(&self) -> Option<String> {
            None
        }
    }

    fn answer(r: &Request) -> Result<Response, Error> {
        let body = |status, s: &str| Ok(Response { status, body: Zeroizing::new(s.into()), ..Default::default() });
        match (r.method, r.path.as_str()) {
            ("GET", "/redfish/v1/") => body(200, r#"{"Systems":{"@odata.id":"/redfish/v1/Systems"}}"#),
            ("GET", "/redfish/v1/Systems") => body(200, r#"{"Members":[{"@odata.id":"/redfish/v1/Systems/1"}]}"#),
            ("GET", _) => body(200, r#"{"Model":"Serveur fictif","Status":{"Health":"OK"}}"#),
            ("POST", _) => {
                let head = |k, v: &str| (k, Zeroizing::new(v.to_string()));
                let headers = vec![head("X-Auth-Token", "jeton"), head("Location", "/redfish/v1/SessionService/Sessions/1")];
                Ok(Response { status: 201, headers, ..Default::default() })
            }
            _ => body(200, ""),
        }
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, hublot_core::ThemeChoice::Dark);
        ctx
    }

    fn host() -> HealthHost {
        let mut e = Entry::new("carte", hublot_core::Protocol::Web);
        (e.host, e.web_kind, e.username) = ("carte.exemple".into(), WebKind::Ilo, "essai".into());
        HealthHost::idle(e, Zeroizing::new("fictif".into()))
    }

    /// Dessine l'onglet seul : textes affichés avec leur zone, et demandes faites à l'application.
    fn draw(
        ctx: &egui::Context,
        h: &mut HealthHost,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> (Vec<(String, egui::Rect)>, Vec<HyperAction>) {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut asked = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            let p = theme::palette(ui.ctx());
            asked.extend(h.ui(ui, &p));
        });
        out.textures_delta.clear();
        let text = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect())),
            _ => None,
        };
        (out.shapes.iter().filter_map(text).collect(), asked)
    }

    const SIZE: egui::Vec2 = egui::vec2(1100.0, 1600.0);

    /// Attend la fin du relevé et rend toutes les demandes faites jusque-là.
    fn wait(ctx: &egui::Context, h: &mut HealthHost) -> Vec<HyperAction> {
        let limit = Instant::now() + Duration::from_secs(60);
        let mut out = Vec::new();
        while h.connecting() {
            assert!(Instant::now() < limit, "relevé jamais fini");
            out.extend(draw(ctx, h, SIZE, vec![]).1);
            std::thread::sleep(Duration::from_millis(5));
        }
        // Plusieurs images de plus : rien ne repart seul.
        for _ in 0..5 {
            out.extend(draw(ctx, h, SIZE, vec![]).1);
        }
        out
    }

    fn click(ctx: &egui::Context, h: &mut HealthHost, label: &str) -> Vec<HyperAction> {
        let shown = draw(ctx, h, SIZE, vec![]).0;
        let pos = shown.iter().find(|(t, _)| t.contains(label)).unwrap_or_else(|| panic!("« {label} » absent")).1.center();
        let button =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut out = draw(ctx, h, SIZE, vec![egui::Event::PointerMoved(pos)]).1;
        out.extend(draw(ctx, h, SIZE, vec![button(true)]).1);
        out.extend(draw(ctx, h, SIZE, vec![button(false)]).1);
        out
    }

    fn sessions(f: &Fake) -> (usize, usize) {
        let calls = f.calls();
        let count = |m: &str| calls.iter().filter(|c| c.starts_with(m)).count();
        (count("POST"), count("DELETE"))
    }

    #[test]
    fn un_releve_une_mesure_et_rien_en_boucle() {
        let (ctx, f) = (context(), Fake::new(answer));
        let mut h = host();
        h.run(&ctx, Box::new(f.clone()));
        let out = wait(&ctx, &mut h);
        assert!(matches!(&out[..], [HyperAction::Reading(Ok(Content::Health { model, .. }))] if model == "Serveur fictif"));
        assert_eq!(sessions(&f), (1, 1), "session fermée, et aucun second relevé");
        // Relevé suivant coupé : l'ancien reste affiché, avec la raison.
        h.run(&ctx, Box::new(Fake::new(|_| Err(Error::Timeout))));
        let out = wait(&ctx, &mut h);
        assert!(matches!(&out[..], [HyperAction::Reading(Err(_))]));
        let shown = draw(&ctx, &mut h, SIZE, vec![]).0;
        for want in ["Serveur fictif", "Non actualisé : Le serveur ne répond pas", "Relevé à l'instant"] {
            assert!(shown.iter().any(|(t, _)| t == want), "« {want} » absent de {shown:?}");
        }
    }

    #[test]
    fn mot_de_passe_refuse_demande_un_geste() {
        let ctx = context();
        let f = Fake::new(|r| match r.method {
            "POST" => Ok(Response { status: 401, ..Default::default() }),
            _ => answer(r),
        });
        let mut h = host();
        h.run(&ctx, Box::new(f.clone()));
        let out = wait(&ctx, &mut h);
        assert!(matches!(&out[..], [HyperAction::Reading(Err(_))]));
        assert!(matches!(&h.state, State::Login(why) if !why.is_empty()) && h.password.is_empty(), "le mot de passe refusé est oublié");
        click(&ctx, &mut h, "Se connecter");
        assert_eq!((sessions(&f), h.connecting()), ((1, 0), false), "rien ne repart sans nouveau mot de passe");
    }

    #[test]
    fn certificat_a_accepter_avant_tout_envoi() {
        let ctx = context();
        let sha = "ab".repeat(32);
        for (e, title) in [
            (Error::Certificate(sha.clone()), "Certificat non reconnu"),
            (Error::CertificateChanged(sha.clone()), "Le certificat de ce serveur a changé"),
        ] {
            let f = Fake::new(move |_| Err(e.clone()));
            let mut h = host();
            h.run(&ctx, Box::new(f.clone()));
            wait(&ctx, &mut h);
            assert!(draw(&ctx, &mut h, SIZE, vec![]).0.iter().any(|(t, _)| t == title), "{title}");
            let out = click(&ctx, &mut h, "Accepter ce certificat");
            assert!(matches!(&out[..], [HyperAction::Trust(s)] if *s == sha), "accepté par un clic seulement");
            assert_eq!(f.calls(), ["GET /redfish/v1/"], "ni mot de passe ni seconde demande");
        }
    }

    #[test]
    fn onglet_ferme_la_lecture_s_arrete_et_la_session_aussi() {
        let (arrived, at_systems) = channel();
        let (go, resume) = channel::<()>();
        let (closed, done) = channel();
        let f = Fake::new(move |r| {
            if r.path == "/redfish/v1/Systems" {
                arrived.send(()).unwrap();
                resume.recv().unwrap();
            }
            if r.method == "DELETE" {
                closed.send(()).unwrap();
            }
            answer(r)
        });
        let mut h = host();
        h.run(&context(), Box::new(f.clone()));
        at_systems.recv_timeout(Duration::from_secs(60)).unwrap();
        drop(h);
        go.send(()).unwrap();
        done.recv_timeout(Duration::from_secs(60)).unwrap();
        let session = "/redfish/v1/SessionService/Sessions";
        let want = ["GET /redfish/v1/".into(), format!("POST {session}"), "GET /redfish/v1/Systems".into(), format!("DELETE {session}/1")];
        assert_eq!(f.calls(), want);
    }

    /// Hublot se ferme pendant un relevé : la carte ne garde pas une session ouverte.
    #[test]
    fn la_fermeture_attend_la_fin_de_session() {
        let (arrived, at_systems) = channel();
        let f = Fake::new(move |r| {
            if r.path == "/redfish/v1/Systems" {
                arrived.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(300));
            }
            answer(r)
        });
        let mut h = host();
        h.run(&context(), Box::new(f.clone()));
        at_systems.recv_timeout(Duration::from_secs(60)).unwrap();
        drop(h);
        wait_sessions(Duration::from_secs(60));
        assert_eq!(sessions(&f), (1, 1));
    }

    #[test]
    fn jamais_en_http() {
        let mut h = host();
        h.entry.host = "http://127.77.1.1".into();
        h.start(&context());
        assert!(matches!(&h.state, State::Failed(why) if why.contains("HTTPS")) && !h.connecting());
    }

    #[test]
    fn problemes_en_premier_et_copie() {
        let ctx = context();
        let mut e = Entry::new("carte", hublot_core::Protocol::Web);
        e.web_kind = WebKind::Ilo;
        let mut h = HealthHost::demo(e);
        let order = |r: &Report| families(r).iter().map(|(t, _)| *t).collect::<Vec<_>>();
        let (_, report) = h.data.clone().unwrap();
        assert_eq!(order(&report), ["Disques", "RAID", "Alimentations", "Ventilateurs", "Températures", "Mémoire"]);
        let mut hot = report.clone();
        (hot.disks[2].state, hot.temperatures[1].part.state) = (Condition::Good, Condition::Failed);
        assert_eq!(order(&hot)[..2], ["Températures", "RAID"]);
        assert_eq!(families(&hot)[0].1[0].0.name, "CPU 2");
        for theme_choice in [hublot_core::ThemeChoice::Dark, hublot_core::ThemeChoice::Light] {
            theme::apply(&ctx, theme_choice);
            for _ in 0..3 {
                draw(&ctx, &mut h, SIZE, vec![]);
            }
            let shown = draw(&ctx, &mut h, SIZE, vec![]).0;
            let y = |text: &str| shown.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("« {text} » absent")).1.center().y;
            assert!(y("Disque 3") < y("Disque 1"), "le disque en panne passe devant");
            let aligned = |(t, r): &(String, egui::Rect)| t == "En panne" && (r.center().y - y("Disque 3")).abs() < 4.0;
            assert!(shown.iter().any(aligned), "l'état se lit sur la ligne du disque");
            assert!(y("54 °C, critique à 90 °C") > y("Absent"));
        }
        let shown = draw(&ctx, &mut h, SIZE, vec![]).0;
        let line = shown.iter().find(|(t, _)| t == "FICTIF1234").unwrap().1.center().y;
        let copy = shown.iter().find(|(t, r)| t == ic::COPY && (r.center().y - line).abs() < 8.0).unwrap().1.center();
        let button = |pressed| egui::Event::PointerButton {
            pos: copy,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(&ctx, &mut h, SIZE, vec![egui::Event::PointerMoved(copy)]);
        draw(&ctx, &mut h, SIZE, vec![button(true)]);
        let out = draw(&ctx, &mut h, SIZE, vec![button(false)]).1;
        assert!(matches!(&out[..], [HyperAction::Copy(s)] if s == "FICTIF1234"));
        assert!(matches!(&click(&ctx, &mut h, "Relever à nouveau")[..], [HyperAction::Ok(_)]), "la démo ne contacte personne");
    }
}
