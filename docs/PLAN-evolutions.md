# Plan des 9 évolutions de Hublot

Phase 0, analyse du code au commit `d349721` (`main`). Aucun code n'a été modifié.

## 1. Ce qui existe aujourd'hui

### Interface

- **egui / eframe 0.38.1**, en mode immédiat : toute l'interface est redessinée à chaque image.
- Un seul binaire, `crates/hublot` → `hublot.exe`, portable.
- La logique sans interface est dans `crates/hublot-core`.
- Les écrans sont des panneaux egui à position fixe :
  - barre du haut : `chrome.rs` ;
  - arbre : `sidebar.rs` ;
  - zone centrale à onglets : `tabs.rs`, avec l'enum `Tab` dans `app.rs` ;
  - barre d'état : `chrome.rs`.
- Les fenêtres modales passent par `egui::Modal`.
- Le thème clair/sombre et les constantes d'espacement sont dans `theme.rs`.

### Base de données

| Fichier | Contenu | Chiffrement |
|---|---|---|
| `data.json` à côté de l'exe (`store::portable_dir`) | `Database { version, settings, entries }` en JSON (serde) | **aucun** : il ne contient aucun secret |
| `vault.bin` à côté de l'exe | mots de passe, indexés par l'UUID de la fiche | Argon2id (64 Mio, 3 passes) + XChaCha20-Poly1305, en-tête `RLVT` |

- **Ce n'est pas du SQLite** : il n'y a donc pas d'API de sauvegarde du moteur.
- Les deux fichiers sont écrits de façon atomique (fichier `.tmp` puis `rename`).
- **Versionnement** : `DB_VERSION = 1`. Les champs ajoutés jusqu'ici reposent sur `#[serde(default)]`, sans aucune migration.

### Modèle des fiches

`model.rs` et `rdp_options.rs`.

- `Entry` contient :
  - id, nom, dossier (chemin texte `A/B`), protocole, hôte, port, utilisateur, domaine ;
  - tags, notes, favori ;
  - `rdp: RdpOptions`, soit environ 60 options ;
  - `last_used`, `credentials`, `status`, `expires`, `color: Option<String>`, `priority`, `tab_title`.
- **Les dossiers ne sont pas des objets** : ce sont des chaînes portées par les fiches. Ils n'ont donc ni icône ni couleur aujourd'hui.
- Protocoles : RDP, SSH, VNC, Web, PowerShell.

### Sessions

**Aucune session n'est intégrée** dans la fenêtre. Tout est lancé en externe :

| Protocole | Lancement |
|---|---|
| RDP | `.rdp` temporaire puis `mstsc.exe`, mot de passe via `cmdkey` |
| SSH, PowerShell | Windows Terminal, ou `cmd /c start` |
| Web | navigateur par défaut |
| VNC | client configuré |

Deux écarts avec les nouvelles exigences :

- `cmdkey /pass:<mot de passe>` met le mot de passe **dans la ligne de commande**. Il faut passer par `CredWriteW`.
- Le `.rdp` temporaire n'est **jamais supprimé**.

### Réglages

- `Settings` est stocké dans `data.json`.
- Il contient : thème, Windows Terminal, client VNC, chemins des outils externes, dernier benchmark.
- L'écran des réglages est un onglet (`tabs.rs`).

### Outillage

- Chaîne GNU (WinLibs) et CI GitHub Actions (`.github/workflows/ci.yml`).
- **`rustfmt` n'est pas installé** et le code n'a jamais été formaté. Le premier `cargo fmt --check` échouera sur presque tous les fichiers (voir la décision D4).

## 2. Décisions à valider

**D1 — Sessions intégrées.** Les évolutions 1 (« Ouverture : intégrée »), 3 (vue côte à côte de RDP et SSH) et 5 supposent des sessions **affichées dans Hublot**, ce qui n'existe pas. C'est le plus gros chantier du plan.

| Option | Pour | Contre |
|---|---|---|
| **A. Contrôle ActiveX RDP de Windows** (`mstscax.dll`, le moteur de mstsc et de RDM) hébergé dans une fenêtre enfant via la crate `windows` | Même moteur que mstsc : passerelle, broker, NLA, RemoteApp et redirections fonctionnent comme aujourd'hui | Le COM est écrit à la main en liaison tardive (`IDispatch`), car `windows` ne fournit pas MSTSCLib. La fenêtre native passe toujours au-dessus d'egui : on la masque quand un menu ou la palette s'ouvre. |
| B. IronRDP 0.19 (pur Rust, rendu dans egui) | Aucun problème de superposition, tout en Rust | Parité incomplète avec mstsc (broker RDS, `.rdp` signé, certaines redirections). Plus de code de rendu et d'entrées clavier/souris. |
| C. Capturer la fenêtre mstsc (`SetParent`) | Peu de code | Fragile (focus, DPI, plein écran), non supporté par Microsoft. Rejeté. |

**Recommandation : A pour RDP.**

Pour SSH, la recommandation est un terminal intégré dessiné dans egui, à partir de `alacritty_terminal` (analyse VT) et d'une pseudo-console Windows (ConPTY) qui lance `ssh.exe`. La crate `egui_term` 0.1 vise egui 0.31 et n'est pas utilisable : le rendu de la grille est à écrire, environ 400 lignes.

Pour VNC et PowerShell, on garde le lancement externe : « intégré » n'est pas proposé pour ces protocoles.

**D2 — Navigateur intégré.**

| Option | Pour | Contre |
|---|---|---|
| **wry 0.58.2 (WebView2)** | Chromium Edge déjà présent sur Windows 11, exe toujours unique, environ 2 Mo de plus, API Rust maintenue (Tauri) | Fenêtre native au-dessus d'egui, même contrainte que D1-A. Dossier de profil à placer à côté de l'exe. |
| CEF (`cef-rs`) | Chromium embarqué, contrôle total | 150 à 200 Mo de DLL à côté de l'exe, ce qui n'est plus un exe portable unique. Build lourd sous GNU. |

**Recommandation : wry.**

**D3 — Bitwarden.**

| Option | Pour | Contre |
|---|---|---|
| **CLI officielle `bw`, appelée à la demande** (`bw unlock --passwordenv`, `bw list items --url`, `bw get item`), session passée par la variable d'environnement `BW_SESSION` du seul processus enfant | Voie officielle. Rien sur le disque, rien dans la ligne de commande. Clé de session gardée en mémoire (`Zeroizing<String>`). | `bw.exe` à fournir (exe portable officiel, chemin dans les réglages). Environ 0,3 à 1 s par appel, d'où un cache mémoire des éléments, vidé au verrouillage. |
| `bw serve` (API REST locale) | Rapide | Pas d'authentification sur l'API : tout processus local peut lire le coffre tant qu'il est déverrouillé. Rejeté. |
| SDK Bitwarden en Rust | — | Le SDK public cible Secrets Manager, pas le coffre personnel. Rejeté. |

**Recommandation : CLI `bw` à la demande.**

Le remplissage automatique injecte un script WebView2 seulement si l'**origine** de la page correspond exactement à l'URI de l'élément (schéma, hôte et port), comme les règles de correspondance de Bitwarden.

**D4 — Formatage.**

1. Installer le composant `rustfmt`.
2. Ajouter un `rustfmt.toml` (`max_width = 140`, pour rester proche du style actuel).
3. Faire un commit « cargo fmt » qui ne contient que du formatage, au début de la phase 1.

C'est un ajout de fichier de configuration. Il vaut à valider.

**D5 — Icônes perso.** Elles sont copiées dans `icons/` à côté de l'exe, sous le nom de leur hash SHA-256 tronqué, ce qui garde la portabilité. La fiche ne garde que ce nom. Le SVG est rendu par `resvg`, déjà utilisé par `tools/icongen`.

## 3. Migration de la base (commune à toutes les phases)

- `DB_VERSION` passe de 1 à 2, puis augmente d'une unité par phase qui change le schéma.
- Nouveau module `store/migrate.rs` :
  - au chargement, si `version < DB_VERSION`, la base est d'abord copiée en `data.json.v<ancienne>.bak` ;
  - les fonctions `migrate_1_to_2`, etc. sont appliquées sur le JSON brut (`serde_json::Value`) ;
  - le fichier est réécrit de façon atomique.
- Une base de version supérieure est refusée en lecture seule, comme pour un carnet illisible aujourd'hui.
- Les nouveaux champs gardent `#[serde(default)]` : une base v2 reste lisible par la v1 tant qu'aucun type n'est changé. Tous les ajouts ci-dessous sont des champs nouveaux.
- Les tests portent sur des copies dans `tempfile`, jamais sur ta base.

## 4. Les phases

### Phase 1 : icônes et couleurs (2), analyseur de mot de passe (6)

**Fichiers**

| Fichier | Changement |
|---|---|
| `hublot-core/src/model.rs` | `Entry.icon: Option<EntryIcon>` (`Builtin(String)` ou `Custom(String)`) |
| `hublot-core/src/store.rs` | `Database.folders: BTreeMap<String, FolderMeta { icon, color }>`, plus le suivi des renommages et déplacements de dossiers |
| nouveau `hublot-core/src/icons.rs` | import PNG/SVG/ICO, hash, copie dans `icons/` |
| nouveau `hublot-core/src/pwcheck.rs` | score, conseils, réutilisation par empreinte en mémoire |
| `hublot/src/theme.rs` | palette prédéfinie (12 couleurs), jeu d'icônes intégré (glyphes Segoe Fluent déjà chargés) |
| nouveau `hublot/src/icon_picker.rs` | sélecteur d'icône et de couleur |
| `sidebar.rs`, `tabs.rs`, `palette.rs` | affichage des icônes et couleurs dans l'arbre, les listes, les onglets et la palette |
| `editor.rs` | jauge du mot de passe, conseils, alerte de réutilisation (coffre ouvert) |

**Crates**

| Crate | Version | Raison |
|---|---|---|
| `zxcvbn` | 3.1.2 | Estimation de robustesse de référence, hors ligne (dictionnaires intégrés, environ 1 Mo de plus dans l'exe) |
| `resvg` | 0.47 | Rendu des SVG importés (déjà dans le dépôt pour `icongen`) |
| `image` | ajout de la fonctionnalité `ico` | Lecture des ICO |
| `sha2` | 0.11 | Nom des icônes importées |

**Schéma** : v1 → v2 avec `entries[].icon` et `folders`. La migration ne fait qu'ajouter des valeurs par défaut.

**Risques**

- Une icône SVG malformée : rendu borné à 256 px, erreur affichée.
- La réutilisation n'est détectable qu'avec le coffre ouvert. On compare des empreintes BLAKE/SHA calculées en mémoire, jamais écrites.

### Phase 2 : ouverture externe (1), import/export `.rdp` (7)

**Fichiers**

| Fichier | Changement |
|---|---|
| `model.rs` | `Entry.open_mode: OpenMode { Integrated, External }` (externe par défaut, seul mode disponible avant la phase 4), `Entry.rdp_file: Option<RdpFileData>` |
| nouveau `hublot-core/src/rdpfile.rs` | parseur et écrivain `.rdp` (voir ci-dessous) |
| nouveau `hublot-core/src/wincred.rs` | `CredWriteW` / `CredDeleteW` pour `TERMSRV/<hôte>` (FFI `advapi32`, comme `icmp.rs`) |
| `launch.rs` | `cmdkey /pass` remplacé par `wincred` ; suppression du `.rdp` temporaire et nettoyage de l'identifiant (à la sortie de mstsc, au plus tard après 60 s) ; terminal SSH configurable (Windows Terminal, `ssh.exe` dans une console, PuTTY) ; modèle de commande par protocole avec `{host}`, `{port}`, `{user}`, découpé en arguments sans shell |
| `store.rs` (`Settings`) | `ssh_terminal`, `command_templates: BTreeMap<Protocol, String>` |
| `sidebar.rs` | « Ouvrir en externe » dans le menu contextuel |
| `editor.rs`, `editor_rdp.rs` | réglage « Ouverture » ; avertissement « la signature sera perdue » |
| `app.rs`, `chrome.rs`, `palette.rs` | « Importer un .rdp… » et « Exporter en .rdp… » |

**Parseur `.rdp`**

- Lecture en UTF-16 LE avec BOM (format de mstsc) ou en UTF-8.
- Le fichier est gardé comme une **liste ordonnée** de lignes `clé:type:valeur`, clés inconnues comprises.
- Les clés connues alimentent `RdpOptions`. L'export réécrit la liste d'origine dans son ordre, en ne changeant que les valeurs modifiées. Les nouvelles clés sont ajoutées en fin de liste.
- Fichier signé (`signscope` et `signature`) :
  - les **octets d'origine** sont gardés (base64 dans `data.json`, quelques Ko) avec la liste des clés couvertes ;
  - à l'ouverture et à l'export, ces octets sont utilisés tels quels tant qu'aucun champ couvert n'a changé ;
  - le test de changement compare les valeurs normalisées des clés de `signscope`.
- Une fiche importée depuis un `.rdp` signé s'ouvre toujours dans mstsc (externe), qui vérifie la signature.

**Crates** : aucune (FFI à la main pour `advapi32`).

**Schéma** : v2 → v3 avec `open_mode`, `rdp_file`, et les réglages de lancement.

**Risques**

- Encodages exotiques : tests sur des fichiers UTF-16 et UTF-8, CRLF et LF.
- La signature d'un fichier produit par un broker RDS ne peut pas être testée sans broker. Un fichier signé fictif servira aux tests octet par octet ; le test réel est à faire à la main.

### Phase 3 : sauvegardes planifiées (8)

**Fichiers**

- Nouveau `hublot-core/src/backup.rs` :
  - `Destination { path, schedule: Interval(min) | Daily(HH:MM), keep: u32, last: Option<BackupStatus> }` ;
  - `due(now, last, schedule)` et `run(dest, db_snapshot, vault_path)` ;
  - rétention et vérification.
- `store.rs` (`Settings.backups: Vec<Destination>`).
- `app.rs` : contrôle toutes les 30 s et rattrapage au démarrage, dans un fil.
- `tabs.rs` : section « Sauvegardes » des réglages, avec statut, date et « Sauvegarder maintenant ».
- `toast.rs` : notification d'échec.

**Cohérence sans moteur SQL**

- `data.json` est **reconstruit depuis la base en mémoire**. Hublot en est le seul écrivain, donc l'instantané est cohérent.
- `vault.bin` est copié en octets. Il est écrit par `rename` atomique, donc on lit l'ancienne ou la nouvelle version complète.
- Les deux vont dans `hublot-AAAAMMJJ-HHMMSS.tmp/`, puis le dossier est renommé.
- Vérification de la copie :
  - le JSON est relu en `Database` ;
  - l'en-tête et la taille du coffre sont contrôlés ;
  - si le coffre est ouvert, la copie est aussi déchiffrée en mémoire pour un test complet.

**Planification**

- L'heure locale vient de `FileTimeToLocalFileTime` (FFI déjà utilisée par le multi-ping dans `multiping::local_parts`).
- La rétention supprime les dossiers `hublot-*` les plus anciens au-delà de `keep`, uniquement dans le dossier de destination et uniquement ceux créés par Hublot, reconnus par leur nom et un fichier `hublot-backup.json`.

**Crates** : aucune.

**Schéma** : v3 → v4 avec `settings.backups`.

**Risques**

- Destination OneDrive ou Google Drive en cours de synchronisation : le `rename` peut échouer, d'où un nouvel essai, puis le statut d'erreur.
- Les sauvegardes ne contiennent aucun mot de passe en clair : le coffre reste chiffré.

### Phase 4 : vue côte à côte (3), interface modulable (5)

**Fichiers**

| Fichier | Changement |
|---|---|
| `app.rs`, `tabs.rs` | la zone d'onglets devient un `egui_dock::DockState<Tab>` (zones imbriquables, séparateurs redimensionnables, onglet glissé vers un bord, focus par zone) |
| `sidebar.rs`, `chrome.rs` | les panneaux (arbre, favoris, détails, barre d'état) deviennent des onglets du dock : déplaçables, ancrables, masquables |
| nouveau `hublot/src/layout.rs` | disposition sérialisée dans `layout.json` à côté de l'exe ; « Réinitialiser la disposition » |
| nouveau `hublot/src/rdp_embed.rs` | session RDP intégrée (D1-A, ActiveX) |
| nouveau `hublot/src/term_embed.rs` | terminal SSH intégré (ConPTY + `alacritty_terminal`) |
| nouveau `hublot/src/native_child.rs` | positionnement des fenêtres enfants selon le rectangle egui, masquage sous les menus et modales, DPI |

**Crates**

| Crate | Version | Raison |
|---|---|---|
| `egui_dock` | 0.23.0 | Dock compatible egui 0.38, avec sérialisation serde |
| `windows` | 0.62 | Hébergement ActiveX (COM, OLE, fenêtres) et ConPTY |
| `alacritty_terminal` | 0.26 | Émulation VT pour le terminal SSH |

**Schéma** : aucun dans `data.json`. La disposition est stockée dans `layout.json`, avec sa propre version et un retour à la disposition par défaut si elle est illisible.

**Risques**

- **Le plus élevé du plan** : COM ActiveX en Rust, superposition des fenêtres natives, focus clavier entre egui et ActiveX, DPI par écran.
- Un prototype RDP intégré ouvre la phase. Si un blocage persiste après trois essais, je m'arrête et je t'explique.

### Phase 5 : navigateur intégré et Bitwarden (4)

**Fichiers**

| Fichier | Changement |
|---|---|
| nouveau `hublot/src/web_embed.rs` | WebView2 via wry dans une zone du dock, profil dans `webview/` à côté de l'exe |
| nouveau `hublot-core/src/bitwarden.rs` | appels `bw` (unlock, list, get), session en `Zeroizing<String>`, verrouillage après un délai configurable, cache mémoire vidé au verrouillage |
| `model.rs` | `Entry.bitwarden_item: Option<String>` (identifiant de l'élément, jamais son contenu) |
| `launch.rs`, `app.rs` | identifiants RDP et SSH pris dans Bitwarden quand la fiche y est liée |
| `tabs.rs` | réglages Bitwarden (chemin de `bw.exe`, délai de verrouillage) ; écran de déverrouillage |

**Crates**

| Crate | Version | Raison |
|---|---|---|
| `wry` | 0.58.2 | WebView2 |

**Schéma** : v4 → v5 avec `bitwarden_item` et les réglages Bitwarden.

**Risques**

- Rien de Bitwarden n'est journalisé : la sortie de `bw` n'est ni affichée ni loguée en cas d'erreur, seul le code de sortie l'est.
- Remplissage sur la mauvaise origine : correspondance exacte de l'origine.
- WebView2 absent (rare sous Windows 11) : message clair, puis ouverture dans le navigateur externe.

### Phase 6 : audit de l'interface (9)

- Pas de nouvelle crate ni de changement de schéma.
- Une seule échelle d'espacement dans `theme.rs` (4, 8, 12, 16, 24), appliquée partout.
- Contraste vérifié par calcul (ratio WCAG au moins 4,5:1 pour le texte), avec un test unitaire sur les deux palettes.
- Captures automatiques (`--screenshot`) de chaque écran aux échelles 1.0, 1.25, 1.5 et 2.0 (`pixels_per_point`).
- Taille minimale de fenêtre définie dans `main.rs`.
- Journal détaillé dans `docs/UI-AUDIT.md`.
- Risque : un scintillement propre aux fenêtres natives (phases 4 et 5) ne se voit qu'à la main.

## 5. Vérifications à chaque phase

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo build --release
cargo test
```

Tests ajoutés au minimum :

- **Parseur `.rdp`** : aller-retour sans perte, clés inconnues conservées dans l'ordre, fichier signé non modifié réexporté à l'identique octet par octet, détection d'une modification couverte par `signscope`.
- **Analyseur de mot de passe** : scores attendus sur une série de mots de passe, conseils, réutilisation.
- **Sauvegardes** : échéance par intervalle et à heure fixe, rattrapage au démarrage après une période éteinte, rétention à N copies, écriture atomique et vérification.
- **Disposition** : aller-retour de sérialisation et repli sur la disposition par défaut si le fichier est corrompu.
- **Migrations** : chaque palier v1 → v2 → …, copie `.bak` créée, base de version future refusée.

## 6. À valider avant la phase 1

1. **D1** : sessions intégrées par ActiveX pour RDP et terminal ConPTY pour SSH. VNC et PowerShell restent externes.
2. **D2** : wry (WebView2).
3. **D3** : CLI `bw` à la demande.
4. **D4** : `rustfmt` et `rustfmt.toml`, avec un commit de formatage seul.
5. Les crates listées par phase.
6. Les migrations v1 → v5 décrites.
