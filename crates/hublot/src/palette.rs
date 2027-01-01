//! Palette de commandes (Ctrl+K) : chercher une connexion ou une action et la
//! lancer au clavier. Recherche floue, ↑/↓, Entrée, Ctrl+Entrée, Échap.
use eframe::egui::{self, Align2, CornerRadius, FontId, Key, RichText, Sense};
use hublot_core::model::{type_label, ENTRY_TYPES};
use hublot_core::query::{self, Query};
use hublot_core::{fuzzy, Protocol, WebKind};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic};

#[derive(Default)]
pub struct PaletteState {
    pub query: String,
    pub sel: usize,
}

#[derive(Clone, Copy)]
enum Cmd {
    New(Protocol, WebKind),
    Import,
    Migrate,
    Group(Uuid),
    Export,
    Tools,
    MultiPing,
    Scanner,
    Settings,
    Theme,
    ExpandAll,
    CollapseAll,
    Vault,
    RdmPasswords,
    Journal,
    Log,
    Update,
    Wiki,
    Versions,
    Report,
    Dashboard,
    Account,
    UndoMany,
    UndoDelete,
    Discreet,
}

#[derive(Clone, Copy)]
enum Item {
    Entry(Uuid),
    Cmd(Cmd),
}

impl HublotApp {
    fn commands(&self) -> Vec<(Cmd, String, &'static str)> {
        let mut v: Vec<(Cmd, String, &'static str)> =
            ENTRY_TYPES.iter().map(|&(p, k)| (Cmd::New(p, k), tr!("Nouvelle connexion {}", type_label(p, k)), ic::ADD)).collect();
        let group = |g: &hublot_core::LaunchGroup| {
            let at = if g.folder.is_empty() { String::new() } else { format!("  ·  {}", g.folder) };
            (Cmd::Group(g.id), tr!("Lancer {} ({}){at}", g.name, g.entries.len(), at = at), ic::PLAY)
        };
        v.splice(0..0, self.db.groups.iter().map(group));
        v.push((Cmd::Import, tr!("Importer des connexions (Remote Desktop Manager, mRemoteNG, CSV, JSON)").into(), ic::IMPORT));
        v.push((Cmd::Migrate, tr!("Migrer depuis Remote Desktop Manager : connexions et mots de passe").into(), ic::IMPORT));
        v.push((Cmd::Export, tr!("Exporter le carnet (JSON, sans mots de passe)").into(), ic::EXPORT));
        v.push((Cmd::Tools, tr!("Outils réseau : ping, ports, DNS, Wake-on-LAN").into(), ic::NETWORK));
        v.push((Cmd::MultiPing, tr!("Multi-ping : surveiller plusieurs hôtes").into(), ic::NETWORK));
        v.push((Cmd::Scanner, tr!("Scanner réseau : équipements et ports ouverts d'une plage").into(), ic::SEARCH));
        v.push((Cmd::Settings, tr!("Réglages").into(), ic::SETTINGS));
        v.push((Cmd::Theme, tr!("Basculer thème clair / sombre").into(), ic::SUN));
        v.push((Cmd::ExpandAll, tr!("Tout déplier l'arbre des connexions").into(), ic::EXPAND_ALL));
        v.push((Cmd::CollapseAll, tr!("Tout replier l'arbre des connexions").into(), ic::COLLAPSE_ALL));
        let vault = if self.vault.is_some() {
            tr!("Verrouiller le coffre")
        } else if self.vault_exists() {
            tr!("Déverrouiller le coffre")
        } else {
            tr!("Créer le coffre")
        };
        v.push((Cmd::Vault, vault.into(), ic::LOCK));
        v.push((Cmd::RdmPasswords, tr!("Récupérer les mots de passe depuis Remote Desktop Manager").into(), ic::KEY));
        v.push((Cmd::Journal, tr!("Journal des connexions : qui, quand, combien de temps").into(), ic::RECENT));
        v.push((Cmd::Log, tr!("Journal technique : actions, erreurs, plantages").into(), ic::WARNING));
        v.push((Cmd::Update, tr!("Mises à jour : chercher une nouvelle version de Hublot").into(), ic::REFRESH));
        v.push((Cmd::Wiki, tr!("Wiki : aide et mode d'emploi de chaque fonction").into(), ic::HELP));
        v.push((Cmd::Versions, tr!("Notes de version").into(), ic::RECENT));
        v.push((Cmd::Report, tr!("Bilan des mots de passe : score et ancienneté de chacun").into(), ic::KEY));
        v.push((Cmd::Dashboard, tr!("Tableau de bord : état de chaque client").into(), ic::BOARD));
        v.push((Cmd::Account, tr!("Nouveau compte partagé").into(), ic::ADD));
        let discreet = if self.discreet.on() {
            tr!("Couper le mode discret")
        } else {
            tr!("Mode discret : cacher les noms et les adresses pendant un partage d'écran")
        };
        v.push((Cmd::Discreet, discreet.into(), ic::HIDE));
        if self.deleted.is_some() {
            v.push((Cmd::UndoDelete, tr!("Annuler la suppression").into(), ic::REFRESH));
        }
        if let Some(n) = self.can_undo_bulk() {
            v.push((Cmd::UndoMany, trn!("Annuler la modification de {n} fiche(s)", n = n), ic::REFRESH));
        }
        v
    }

    pub fn palette_ui(&mut self, ctx: &egui::Context) {
        let Some(state) = self.palette.as_mut() else { return };
        let p = theme::palette(ctx);
        let query = state.query.clone();
        let commands = self.commands();

        // Résultats : connexions d'abord, puis actions.
        let mut items: Vec<Item> = Vec::new();
        if query.trim().is_empty() {
            let mut seen = Vec::new();
            for e in self.db.recent(5).into_iter().chain(self.db.entries.iter().filter(|e| e.favorite)) {
                if !seen.contains(&e.id) {
                    seen.push(e.id);
                    items.push(Item::Entry(e.id));
                }
            }
            items.extend(commands.iter().take(8).map(|(c, _, _)| Item::Cmd(*c)));
        } else {
            // Un groupe dont le nom contient la recherche passe avant les fiches.
            let named = |c: &Cmd| matches!(c, Cmd::Group(id) if self.db.group(*id).is_some_and(|g| fuzzy::contains(&query, &g.name)));
            let parsed = Query::parse(&query);
            let health = |id| self.health.of(id).unwrap_or(crate::live_ui::Health::Unknown);
            items.extend(commands.iter().filter(|(c, _, _)| named(c)).map(|(c, _, _)| Item::Cmd(*c)));
            // Avec un filtre, on cherche dans un ensemble : la liste défile.
            let most = if parsed.has_filters() { 50 } else { 8 };
            items.extend(parsed.rank(&self.db.entries, health).into_iter().take(most).map(|i| Item::Entry(self.db.entries[i].id)));
            items.extend(
                fuzzy::rank(&query, &commands, |c| c.1.clone())
                    .into_iter()
                    .filter(|(c, _)| !named(&c.0))
                    .take(5)
                    .map(|(c, _)| Item::Cmd(c.0)),
            );
        }

        let state = self.palette.as_mut().unwrap();
        let mut run: Option<(Item, bool)> = None;
        let mut moved = false;
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown)) && !items.is_empty() {
            state.sel = (state.sel + 1).min(items.len() - 1);
            moved = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp)) {
            state.sel = state.sel.saturating_sub(1);
            moved = true;
        }
        // Petite fenêtre : la palette tient dans l'écran, la liste défile dedans.
        let screen = ctx.content_rect();
        let width = (screen.width() - 64.0).clamp(320.0, 600.0);
        let list_max = (screen.height() - 150.0).max(96.0);
        state.sel = state.sel.min(items.len().saturating_sub(1));
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::Enter)) {
            run = items.get(state.sel).map(|it| (*it, true));
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter)) {
            run = items.get(state.sel).map(|it| (*it, false));
        }

        let resp = egui::Modal::new(egui::Id::unique("palette"))
            .frame(egui::Frame::popup(&ctx.style_of(ctx.theme())).inner_margin(egui::Margin::same(12)).fill(p.surface))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ic::SEARCH, 16.0).color(p.accent));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut state.query)
                            .hint_text(tr!("Chercher une connexion ou une action…"))
                            .font(FontId::proportional(17.0))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY),
                    );
                    r.request_focus();
                    if r.changed() {
                        state.sel = 0;
                    }
                });
                ui.add_space(theme::SPACE_M);
                ui.separator();
                if items.is_empty() {
                    ui.add_space(theme::SPACE_ML);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(tr!("Rien ne correspond. Essaie le nom, l'IP ou le dossier.")).color(p.muted));
                        ui.label(RichText::new(hublot_core::lang::tr(query::HELP)).small().color(p.muted));
                    });
                    ui.add_space(theme::SPACE_ML);
                }
                egui::ScrollArea::vertical().max_height(list_max).min_scrolled_height(list_max).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, it) in items.iter().enumerate() {
                        let (glyph, title, sub, color) = match it {
                            Item::Entry(id) => {
                                let e = self.db.get(*id).unwrap();
                                let sub = if e.folder.is_empty() { e.host.clone() } else { format!("{}  ·  {}", e.host, e.folder) };
                                (theme::entry_glyph(e), e.name.clone(), sub, HublotApp::entry_tint(&p, e))
                            }
                            Item::Cmd(c) => {
                                let (_, label, g) = commands.iter().find(|(x, _, _)| matches_cmd(x, c)).unwrap();
                                (*g, label.clone(), String::new(), p.muted)
                            }
                        };
                        let h = if sub.is_empty() { 34.0 } else { 46.0 };
                        let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::click());
                        let selected = i == state.sel;
                        if r.hovered() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
                            state.sel = i;
                        }
                        let painter = ui.painter();
                        // La ligne choisie garde la place de ses raccourcis.
                        let room = rect.width() - if selected { 260.0 } else { 54.0 };
                        if selected {
                            painter.rect_filled(rect, CornerRadius::same(6), p.accent_soft);
                        }
                        let entry_icon = match it {
                            Item::Entry(id) => self.db.get(*id).and_then(|e| e.icon.as_ref()),
                            Item::Cmd(_) => None,
                        };
                        crate::icon_ui::paint(
                            painter,
                            &self.icon_cache,
                            entry_icon,
                            glyph,
                            egui::pos2(rect.left() + 14.0, rect.center().y),
                            15.0,
                            color,
                        );
                        if sub.is_empty() {
                            theme::text_elided(
                                painter,
                                egui::pos2(rect.left() + 42.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                &title,
                                FontId::proportional(14.5),
                                p.text,
                                room,
                            );
                        } else {
                            theme::text_elided(
                                painter,
                                egui::pos2(rect.left() + 42.0, rect.top() + 15.0),
                                Align2::LEFT_CENTER,
                                &title,
                                FontId::new(14.5, theme::semibold()),
                                p.text,
                                room,
                            );
                            theme::text_elided(
                                painter,
                                egui::pos2(rect.left() + 42.0, rect.top() + 33.0),
                                Align2::LEFT_CENTER,
                                &sub,
                                FontId::monospace(12.0),
                                p.muted,
                                room,
                            );
                        }
                        if selected {
                            let hint = if matches!(it, Item::Entry(_)) {
                                tr!("Entrée  connecter    Ctrl+Entrée  fiche")
                            } else {
                                tr!("Entrée")
                            };
                            painter.text(
                                egui::pos2(rect.right() - 12.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                hint,
                                FontId::proportional(11.5),
                                p.muted,
                            );
                        }
                        if selected && moved {
                            r.scroll_to_me(None);
                        }
                        if r.clicked() {
                            run = Some((*it, false));
                        }
                    }
                });
            });
        if resp.should_close() && run.is_none() {
            self.palette = None;
            return;
        }
        if let Some((item, alt)) = run {
            if let Item::Cmd(c) = item {
                if let Some((_, label, _)) = self.commands().into_iter().find(|(x, ..)| matches_cmd(x, &c)) {
                    hublot_core::applog::action(&format!("Palette : {label}"));
                }
            }
            self.palette = None;
            match item {
                Item::Entry(id) if alt => self.show_entry(id),
                Item::Entry(id) => {
                    self.selected = Some(id);
                    self.connect(id);
                }
                Item::Cmd(c) => self.run_cmd(ctx, c),
            }
        }
    }

    fn run_cmd(&mut self, ctx: &egui::Context, c: Cmd) {
        match c {
            Cmd::New(p, k) => self.new_entry(p, k, None),
            Cmd::Import => self.start_import(),
            Cmd::Group(id) => self.launch_group(id),
            Cmd::Migrate => self.open_migration(),
            Cmd::Export => self.export_json(),
            Cmd::Tools => self.open_tab(Tab::Tools),
            Cmd::MultiPing => self.open_multiping(),
            Cmd::Scanner => self.open_scanner(),
            Cmd::Settings => self.open_tab(Tab::Settings),
            Cmd::Theme => self.toggle_theme(ctx),
            Cmd::ExpandAll => self.expand_all(),
            Cmd::CollapseAll => self.collapse_all(),
            Cmd::Vault => {
                if self.vault.is_some() {
                    self.lock();
                } else {
                    self.ask_vault();
                }
            }
            Cmd::RdmPasswords => self.ask_rdm(),
            Cmd::Journal => self.open_journal(),
            Cmd::Log => self.open_log(),
            Cmd::Update => self.ask_update(ctx),
            Cmd::Wiki => self.open_wiki(""),
            Cmd::Versions => self.open_tab(Tab::Versions),
            Cmd::Report => self.open_report(),
            Cmd::Dashboard => self.open_dashboard(),
            Cmd::Account => self.new_account(),
            Cmd::UndoMany => self.undo_bulk(),
            Cmd::UndoDelete => self.undo_delete(),
            Cmd::Discreet => self.toggle_discreet(),
        }
    }
}

fn matches_cmd(a: &Cmd, b: &Cmd) -> bool {
    if std::mem::discriminant(a) != std::mem::discriminant(b) {
        return false;
    }
    match (a, b) {
        (Cmd::New(x, k), Cmd::New(y, l)) => x == y && k == l,
        (Cmd::Group(x), Cmd::Group(y)) => x == y,
        _ => true,
    }
}
