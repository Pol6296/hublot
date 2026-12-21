# Hublot — refonte : plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Renommer Relais en Hublot, lui donner logo et design system clair/sombre, refondre l'interface (arbre, onglets, Ctrl+K, barre système), importer RDM, publier un README illustré et une release.

**Architecture:** Cœur testable `hublot-core` (aucune UI) ; app `hublot` (eframe 0.38) découpée en modules d'écran. Les travaux lents passent par des threads + canaux et `ctx.request_repaint()`.

**Tech Stack:** Rust stable GNU, eframe/egui 0.38.1, sysinfo, roxmltree, csv, winresource (icône), image (PNG des captures).

**Spec:** `docs/superpowers/specs/2026-12-21-hublot-refonte-design.md`

## Global Constraints

- Exe unique `hublot.exe`, portable ; `data.json` et `vault.bin` à côté de l'exe ; aucune DLL non système.
- Formats `data.json` / `vault.bin` compatibles : nouveaux champs en `#[serde(default)]`, magic `RLVT` inchangé.
- Aucun mot de passe dans `data.json`, un log, un `.rdp` ou le dépôt. Fixtures 100 % fictives.
- Build : `stable-x86_64-pc-windows-gnu`, WinLibs dans le PATH, `CARGO_TARGET_DIR=%TEMP%\rt`.
- Chaque PR : `cargo test --workspace` vert, `cargo build` sans warning, `cargo clippy` propre.
- Textes de l'interface en français.

## Review Focus

1. Export RDM avec entrées imbriquées dans des `Group`, chemins `A\B\C` et caractères accentués → dossiers `A/B/C` corrects (test `nested_groups_become_folder_paths`).
2. `Url` RDP de la forme `hote:3390` ou `[::1]:3389` → hôte et port séparés (test `url_with_port_is_split`).
3. Import d'un fichier non RDM / XML invalide → erreur lisible, base intacte (test `invalid_xml_is_an_error`).
4. Recherche floue sur base vide ou requête de 1 caractère → pas de panique, ordre stable (test `empty_and_single_char_queries`).
5. Glisser une fiche sur son propre dossier ou dans la racine → aucune perte (test `move_to_folder_roundtrip` dans store).

---

## PR 1 — Identité (branche `feat/hublot-identite`)

### Task 1: Renommage Relais → Hublot
**Files:** Cargo.toml, crates/hublot*, .cargo/config.toml, README.md
- [ ] Renommer dossiers/crates/binaire, `use hublot_core`, titres « Hublot ».
- [ ] `cargo test --workspace` → 29 passed ; commit.

### Task 2: Logo
**Files:** Create `assets/logo.svg`, `assets/logo-dark.svg`, `assets/icon.svg` (simplifié 16–32 px), `tools/render_icons.py` (rendu PNG/ICO via Pillow, dessin vectoriel natif, pas de flou), `assets/hublot.ico`, `assets/icon-256.png`.
- [ ] Hublot rond, anneau rouille (#B7472A → #E07A3F), 8 rivets, vitre sombre avec écran/curseur ; lisible à 16 px.
- [ ] Commit.

### Task 3: Icône de l'exe et de la fenêtre
**Files:** Create `crates/hublot/build.rs` ; Modify `crates/hublot/Cargo.toml` (build-dep `winresource`), `main.rs` (`with_icon(eframe::icon_data::from_png_bytes(include_bytes!(…)))`).
- [ ] Build ; vérifier l'icône dans l'Explorateur et la barre des tâches ; commit.

### Task 4: Design system + thèmes
**Files:** Create `crates/hublot/src/theme.rs` ; Modify `store.rs` (`Settings.theme: ThemeChoice { System, Light, Dark }`, défaut `System`).
**Interfaces — Produces:** `theme::install(ctx: &egui::Context)` (polices Segoe UI + icônes depuis `C:\Windows\Fonts`, repli egui) ; `theme::apply(ctx, ThemeChoice)` ; `theme::Palette { accent, accent_soft, ok, warn, danger, muted }` via `theme::palette(ctx) -> Palette` ; constantes `SPACE_S/M/L`, `RADIUS`; `theme::icon(name) -> &'static str` (glyphe Fluent).
- [ ] Test core : `settings_theme_defaults_to_system` (un `data.json` sans champ `theme` charge `System`).
- [ ] Implémenter, brancher dans `main.rs`, bouton ☀/☾ ; commit. → **PR 1**

## PR 2 — Interface (branche `feat/hublot-interface`, base PR 1)

### Task 5: Recherche floue (core, TDD)
**Files:** Create `crates/hublot-core/src/fuzzy.rs`.
**Produces:** `pub fn score(query: &str, text: &str) -> Option<i32>` ; `pub fn rank<'a, T>(query: &str, items: &'a [T], key: impl Fn(&T) -> String) -> Vec<(&'a T, i32)>` (tri score desc, puis ordre d'origine).
- [ ] Tests : `subsequence_matches` (`"srvad"` ↔ `"SRV-AD01"`), `no_match_returns_none`, `prefix_beats_middle`, `case_and_accents_ignored` (`"ecole"` ↔ `"École"`), `empty_and_single_char_queries`.
- [ ] Implémenter (sous-séquence ; +bonus début de mot, consécutif, préfixe) ; commit.

### Task 6: Modèle — récents, dossiers
**Files:** Modify `model.rs` (`last_used: Option<u64>` secondes epoch, serde default), `store.rs`.
**Produces:** `Database::recent(n) -> Vec<&Entry>` ; `Database::move_to_folder(id, folder: &str) -> bool` ; `Database::rename(id, name) -> bool` ; `Database::touch(id)`.
- [ ] Tests : `recent_orders_by_last_used`, `move_to_folder_roundtrip`, `rename_trims_and_rejects_empty`.

### Task 7: Outils externes (core)
**Files:** Create `crates/hublot-core/src/external.rs` ; Modify `Settings.tool_paths: BTreeMap<String,String>`.
**Produces:** `enum ExtTool { WinScp, Putty, MobaXterm, Wireshark, AngryIp, AdvancedPortScanner, KeePassXc, Tailscale }` ; `ExtTool::detect(settings) -> Option<PathBuf>` ; `ExtTool::plan(e: &Entry, exe: &Path) -> launch::Plan` (WinSCP `sftp://user@host:port/` ou `scp`, PuTTY `-ssh user@host -P port`, MobaXterm `-newtab "ssh user@host -p port"`, Wireshark `-k -f "host <host>"`, scanners sans argument hôte → IP en argument si accepté) ; `per_entry()` exclut KeePassXC/Tailscale.
- [ ] Tests : `winscp_plan_uses_sftp_url`, `putty_plan_has_port`, `global_tools_not_per_entry`.

### Task 8: Métriques système
**Files:** Create `crates/hublot/src/sysmon.rs` ; dep `sysinfo`.
**Produces:** `struct Snapshot { cpu: f32, temp_c: Option<f32>, ram_used: u64, ram_total: u64, disk_free: u64, disk_total: u64, net_rx_bps: u64, net_tx_bps: u64 }` ; `SysMon::start(ctx) -> SysMon` (thread, 2 s) ; `SysMon::latest() -> Option<Snapshot>` ; `fmt_bytes(u64) -> String` / `fmt_rate(u64)` testés (`fmt_rate(1_500_000) == "1,4 Mo/s"`).

### Task 9: Coquille d'interface
**Files:** Réécriture `app.rs` en `app.rs` (état + boucle), `sidebar.rs`, `tabs.rs`, `palette.rs`, `statusbar.rs`, `toast.rs`, `editor.rs`, `card.rs` ; `tools_ui.rs` devient un onglet ; `vault_ui.rs` déverrouille en thread.
- [ ] Barre haute : logo, recherche → Ctrl+K, ☀/☾, menu ≡ (Importer, Exporter, Coffre, Réglages).
- [ ] Sidebar : Favoris, Récents (5), arbre des dossiers repliables ; DnD fiche → dossier (`dnd_drag_source`/`dnd_drop_zone`) ; F2 rename inline ; menu contextuel complet.
- [ ] Onglets : fiche, éditeur, outils réseau, réglages ; Ctrl+W.
- [ ] Palette Ctrl+K : connexions (`fuzzy::rank`) + actions ; ↑/↓/Entrée/Échap.
- [ ] Raccourcis spec ; Suppr → confirmation modale.
- [ ] Toasts (3 s) ; états vides ; lancement en thread.
- [ ] Barre système (`sysmon`) + état du coffre.
- [ ] `--demo` (données fictives en mémoire, jamais sauvées) et `--screenshot <png> --theme light|dark`.
- [ ] Revue unslop ; build + lancement manuel ; commit. → **PR 2**

## PR 3 — Import RDM (branche `feat/import-rdm`, base PR 2)

### Task 10: Parseur RDM (core, TDD)
**Files:** Create `crates/hublot-core/src/import/{mod.rs,rdm_xml.rs,csv.rs}`, fixtures `crates/hublot-core/tests/fixtures/{sample.rdm,sample.csv}` (fictives).
**Produces:** `struct Imported { entry: Entry, password: Option<String>, encrypted_password: bool }` ; `struct ImportResult { items: Vec<Imported>, unsupported: Vec<String> }` ; `fn parse_file(path) -> Result<ImportResult>` (détecte .rdm/.xml/.csv/.json) ; `fn plan_import(db: &Database, items) -> Vec<(Imported, Option<Uuid>)>` (doublon) ; `enum DupPolicy { Skip, Merge, Duplicate }` ; `fn apply(db, vault: Option<&mut Vault>, plan, policy) -> Report { added, merged, skipped, passwords }`.
- [ ] Tests : `rdp_entry_parsed`, `nested_groups_become_folder_paths`, `url_with_port_is_split`, `clear_password_kept_encrypted_flagged`, `unknown_type_listed_unsupported`, `invalid_xml_is_an_error`, `csv_headers_mapped`, `duplicate_detected`, `merge_fills_empty_only`, `passwords_go_to_vault_not_db`.

### Task 11: Écran d'aperçu + rapport
**Files:** Create `crates/hublot/src/import_ui.rs`.
- [ ] Choix du fichier (thread), aperçu en arbre, compteurs, politique doublons, bouton Importer (coffre requis si mots de passe), rapport toast + résumé ; commit. → **PR 3**

## PR 4 — README et release (branche `docs/readme-release`, base PR 3)

### Task 12: Visuels
- [ ] Captures `docs/assets/screenshot-{light,dark}.png` via `--demo --screenshot`.
- [ ] `docs/assets/banner.svg`, illustrations SVG cohérentes.
### Task 13: README
- [ ] Bannière, badges, sections spec, 4 schémas Mermaid ; workflow CI `.github/workflows/ci.yml` (windows-latest, test + build) pour le badge.
### Task 14: Release + poste
- [ ] Build release, `gh release create v0.2.0 hublot.exe` ; copie dans `C:\Users\FRLIUPLO\Apps\Hublot\` ; raccourci bureau. → **PR 4**
