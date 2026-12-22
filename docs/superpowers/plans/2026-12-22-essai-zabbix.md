# Essai Zabbix et Grafana Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task.

**Goal:** Montrer l'état Zabbix de chaque fiche, une page Problèmes, les dashboards Grafana et un mode TV, dans un exe d'essai effaçable.

**Architecture:** `hublot-core::supervision` contient la logique testée, derrière le trait `Transport`. `hublot::supervision` fait les relevés dans des fils (WinHTTP), l'interface egui, et ouvre la TV dans une fenêtre Windows à part avec WebView2.

**Tech Stack:** Rust, egui 0.38, wry 0.58, crate `windows` 0.62 déjà présente, serde_json, Python (faux serveurs d'essai seulement).

**Spec:** `docs/superpowers/specs/2026-12-22-essai-zabbix.md`

## Global Constraints
- Lecture seule : Zabbix `apiinfo.version`, `host.get`, `problem.get`, `trigger.get` ; Grafana `GET`.
- Un jeton n'apparaît dans aucun fichier JSON, journal, URL, message d'erreur, capture ou ligne de commande.
- Aucune crate ajoutée. `Cargo.toml`, `build.rs`, CI, schéma de `data.json` et format du coffre inchangés (sauf la version, tâche 8).
- État inconnu jamais affiché en vert. Sans serveur configuré : aucun appel réseau de supervision, rien de visible hors Réglages.
- Aucun appel réseau dans le fil de l'interface. Durée maximale 10 s par étape réseau.
- Code, commentaires et textes en français, tutoiement, style du projet, `max_width = 140`, zéro avertissement clippy.
- Fichiers existants : points de branchement seulement, aucun refactor.
- Données fictives : IP `192.0.2.0/24`, `198.51.100.0/24`, domaines `.test`.
- Commits en français, terminés par `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. Aucun push.
- Environnement : `. /tmp/envz.sh` avant chaque `cargo` (Git Bash), `-j 4`.

## Review Focus
1. Deux clients avec la même IP privée : une fiche ne prend que l'hôte du serveur de son dossier (tâche 2).
2. Réponse partielle (hôtes lus, problèmes en échec) : relevé en échec, jamais « aucun problème » (tâche 2).
3. Coffre verrouillé après 15 min pendant la TV : la TV continue, les pastilles passent à « inconnu » (tâche 5).
4. Nom de problème contenant du HTML : affiché tel quel sur le mur (tâche 6).
5. Coffre ouvert avec `supervision.json` illisible : les jetons ne sont pas purgés comme orphelins (tâche 5).

---

### Task 1: Types partagés
Fait : `crates/hublot-core/src/supervision/mod.rs` et les signatures de `zabbix.rs`, `grafana.rs`, `matching.rs`.

### Task 2: Client Zabbix et association
**Files:** `crates/hublot-core/src/supervision/zabbix.rs`, `matching.rs`. Aucun autre.
**Interfaces:** Consumes les types de `mod.rs`. Produces les signatures déjà posées ; ne pas les changer.

- [ ] Tests `zabbix.rs` avec un faux `Transport` qui note chaque requête : réponse normale ; liste vide ; 500 problèmes ; jeton refusé → `Denied` ; droits insuffisants → `Forbidden` ; `Timeout` et `Certificate` transmis tels quels ; JSON invalide → `Unreadable` ; version `6.4.0` et `7.2.1` → `Version` ; `problem.get` en échec après `host.get` réussi → échec ; identifiants et dates reçus en texte ou en nombre ; seules méthodes envoyées ⊂ les quatre permises ; erreur de l'API dont `data` recopie le jeton → le jeton est absent de `{e}` et `{e:?}`.
- [ ] `fetch` : `POST {base}/api_jsonrpc.php`. 1) `apiinfo.version`, `params: []`, **sans** jeton ; refuser tout ce qui n'est pas `7.0` ou `7.0.x`. 2) `host.get` `{output:[hostid,host,name,maintenance_status], selectInterfaces:[ip,dns], monitored_hosts:true}`. 3) `problem.get` `{output:[eventid,objectid,name,severity,clock,acknowledged], source:0, object:0, suppressed:false}`, sans `limit`. 4) si des problèmes existent, `trigger.get` `{output:[triggerid], triggerids:[…uniques], selectHosts:[hostid,name], monitored:true}` ; un problème sans trigger renvoyé est ignoré. La méthode envoyée est un `enum` privé, pas un texte libre. HTTP 401 → `Denied`, 403 → `Forbidden`, autre ≠ 200 → `Http`.
- [ ] Erreur JSON-RPC : `data` ou `message` contenant (sans casse) `not authori`, `re-login`, `token expired` → `Denied` ; `no permissions` → `Forbidden` ; sinon `Api(code)`.
- [ ] Tests `matching.rs` : par IP ; par DNS sans casse ni point final ; par nom (`entry.name` ou `entry.host` = nom technique ou affiché) seulement sans correspondance d'adresse ; deux hôtes même IP → `Many` ; même hôte vu par deux interfaces → `One` ; dossier client (`Server::covers`) ; fiche Web dont l'hôte est une URL ; IP non canonique ; `Link` prioritaire ; `Link` vers un hôte disparu → `Lost`, vers un serveur sans relevé → ignoré ; hôte vide, `localhost`, `127.0.0.1`, `0.0.0.0` → `None`.
- [ ] `cargo test -p hublot-core supervision -j 4`, clippy du crate, commit.

### Task 3: Client Grafana
**Files:** `crates/hublot-core/src/supervision/grafana.rs`. Aucun autre.

- [ ] Tests avec un faux `Transport` : réponse normale ; vide ; deux pages (1000 puis 3) ; 401 → `Denied` ; 403 → `Forbidden` ; 500 → `Http(500)` ; JSON invalide → `Unreadable` ; seuls des `GET` ; jeton absent des URL et des erreurs ; `url` hostile (`https://autre`, `//autre`, `/\autre`, `javascript:`) ignorée ; Grafana sous `/grafana`, que `url` contienne ou non ce préfixe.
- [ ] `dashboards` : `GET {base}/api/search?type=dash-db&limit=1000&page=N`, N de 1 à 5, arrêt sous 1000 résultats. Adresse = origine + `url` si `url` commence par le chemin de la base suivi de `/`, sinon base + `url`. Dossier absent → `""`. Tri dossier puis titre, sans casse.
- [ ] `kiosk_url` : ajoute `kiosk` et `refresh=1m` avec `?` ou `&` ; garde les paramètres présents, dont un `refresh` existant ; idempotent.
- [ ] Tests, clippy, commit.

### Task 4: Faux serveurs
**Files:** Create `tools/faux-serveurs/faux.py`, `tools/faux-serveurs/LISEZMOI.md`. Ne pas toucher au code Rust.
**Interfaces:** Produces `python faux.py --zabbix 18080 --grafana 13000 --tls 18443`, écoute sur `127.0.0.1` seulement, bibliothèque standard, `openssl` pour un certificat auto-signé dans un dossier temporaire. `GET /_scenario/<nom>` change le scénario à chaud : `normal`, `vide`, `gros` (500), `refuse`, `lent` (30 s), `invalide`, `version`, `coupe` (connexion fermée), `memeip`. `GET /_journal` renvoie en JSON les méthodes appelées et si un en-tête `Authorization` était présent, jamais sa valeur.

- [ ] Zabbix : refuse toute méthode hors des quatre permises et le note ; valide les paramètres ; hôtes et problèmes fictifs couvrant les 6 gravités, une maintenance, un nom contenant `<b>`. Identifiants et dates en texte, comme l'API.
- [ ] Grafana : `/api/search`, `/api/health`, `/login` avec cookie, `/d/<uid>/<slug>` : page HTML avec graphiques SVG fictifs, en-tête masqué si `kiosk` est présent ; sans cookie, redirection vers `/login` puis retour.
- [ ] Jetons acceptés : `jeton-fictif-zabbix`, `jeton-fictif-grafana`. Une commande `--verifie` lance chaque scénario et sort en erreur au premier écart, en moins d'une minute.

### Task 5: Relevés et interface
**Files:** Create `crates/hublot/src/supervision/{settings,view}.rs`. Modify `supervision/mod.rs` et les branchements : `main.rs`, `app.rs`, `sidebar.rs`, `tabs.rs`, `dock.rs`, `chrome.rs`, `settings_ui.rs`, `capture.rs`, `session.rs`.
**Interfaces:** Consumes tâches 2, 3, 6 et `http::WinHttp`. Produces `HublotApp::supervision`.

- [ ] Relevé de chaque serveur toutes les 60 s dans un fil, un seul à la fois par serveur, lancé depuis `background()`. Un résultat arrivé après une modification ou une suppression du serveur est jeté. Jeton pris dans le coffre, sinon dans la mémoire de la TV.
- [ ] `Health { Unknown, Choose, Ok, Maintenance, Problem(u8) }` par fiche, recalculé après un relevé, un enregistrement, un verrouillage. Coffre verrouillé, échec ou dernier succès > 150 s → `Unknown`. Aucun relevé réussi : `Unknown` pour toute fiche couverte par le serveur. Tests pour chaque règle et pour les points 3 et 5 de Review Focus.
- [ ] Pastille à droite de la ligne de l'arbre : une forme par état, couleur en plus, texte au survol. Fiche : état, problèmes, et choix de l'hôte si `Choose` ou `Lost`.
- [ ] Réglages › Supervision : liste, ajout, modification, suppression confirmée, « Tester la connexion » dans un fil. Avertissements exacts : « Le jeton circule en clair : utilise https:// dès que possible. » et « N'accepte que si tu connais ce serveur : une machine qui se fait passer pour lui pourrait lire le jeton. » Enregistrer sans coffre ouvert appelle `ask_vault`, sans perdre la saisie.
- [ ] Onglet Supervision (menu visible seulement avec un serveur) : Problèmes, Dashboards, Mode TV. Jamais « Aucun problème » si un serveur est inconnu.
- [ ] Options pour les essais : `--supervision problemes|dashboards|tv`, `--unlock-stdin` (mot de passe maître lu sur l'entrée standard, jamais en argument).

### Task 6: Mode TV
**Files:** Create `crates/hublot/src/supervision/{wall,tv}.rs`. Modify `web_embed.rs` (rendre `ensure_loader` accessible) seulement.
**Interfaces:** Consumes `Board` de `supervision/mod.rs`. Produces :
`wall::html(board: &Board, now: i64) -> String` ;
`tv::screens() -> Vec<Screen { label: String, rect: [i32; 4] }>` (`x, y, largeur, hauteur`, pixels physiques) ;
`tv::Tv::start(rect: [i32; 4], pages: Vec<(Page, Duration)>, web_dir: PathBuf, board: Arc<Mutex<Board>>, capture: Option<PathBuf>) -> Tv` ; `Page { Wall, Web(String) }` ; `Tv::running(&self) -> bool` ; `Tv::stop(&self)` ; `Drop` arrête le fil et l'attend.

- [ ] Mur : HTML complet, `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'`, tailles en `vh`/`vw`, gravité en toutes lettres et par une forme, heure, bandeau « ÉTAT INCONNU » par serveur en échec ou sans succès depuis 150 s, nombre de problèmes non affichés faute de place, « Aucun problème » seulement si tous les serveurs sont connus. Tests : échappement HTML, inconnu jamais présenté comme sain, 500 problèmes, liste vide, aucun serveur.
- [ ] Fenêtre : `WS_POPUP` au premier plan de l'écran choisi, fil dédié avec boucle de messages, STA, veille et extinction de l'écran bloquées par ce fil. Échap quitte quel que soit le contrôle qui a le focus, seulement si la fenêtre TV est au premier plan.
- [ ] Playlist : durée par page, 5 s au moins. Une page unique n'est pas rechargée. Une page en erreur (page d'erreur du navigateur, ou réponse ≥ 500) est rechargée toutes les 15 s.
- [ ] `capture` : image PNG de **sa propre fenêtre** (`PrintWindow`, `PW_RENDERFULLCONTENT`) une fois la page chargée, puis fermeture.
- [ ] Un test `#[ignore]` ouvre la TV hors du premier plan et la referme 20 fois sans fuite de poignée ni de fil.

### Task 7: Essais de bout en bout
- [ ] Exe réel contre `faux.py` : chaque scénario obligatoire, captures claires, sombres, TV 1080p et 4K, TV 30 min avec mesures, copie de la base relue sans perte, recherche des jetons dans tous les fichiers produits.

### Task 8: Revues, version, guide, pré-version
- [ ] `code-review` et `security-review` sur `origin/main...HEAD`, corrections, version `0.9.0-zabbix.1`, titre « Hublot ESSAI », `docs/ESSAI-ZABBIX-GRAFANA.md`, livraison selon la demande.
