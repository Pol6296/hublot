# Hublot — refonte de Relais (conception)

Date : 2026-12-21 · Statut : validé par Pol (mode chef de projet autonome)

## Intention

Pol remplace Remote Desktop Manager (RDM) au quotidien par son propre outil.
But : ouvrir RDM le moins possible, trouver une machine en deux secondes et
s'y connecter sans friction. L'outil doit être beau, réactif, pratique, et
avoir une identité propre (nom, logo, page GitHub soignée).

## Décisions prises

| Sujet | Décision | Origine |
|---|---|---|
| Nom | **Hublot** (fenêtre ronde ouverte sur les machines distantes) | Pol |
| Sessions | RDP/SSH s'ouvrent dans leur propre fenêtre (mstsc, Windows Terminal). RDP intégré dans un onglet = feuille de route | Pol (prompt) |
| Barre du bas | CPU (avec température), RAM, disque, réseau entrée/sortie du poste | Pol |
| Thème | Clair / sombre / suivre Windows (défaut), dans les réglages et via ☀/☾ | Pol |
| Export RDM | Pas d'échantillon fourni : import construit d'après le format XML `.rdm` et CSV, tolérant, testé sur fixtures fictives | Claude |
| Livraison | 4 PR empilées : identité → interface → import → README/release | Pol |
| Fin | Raccourci « Hublot » sur le bureau de frliuplo | Pol |

## Objectifs

1. **Identité** : nom Hublot partout (crates `hublot-core` / `hublot`, `hublot.exe`,
   titre, README). Logo SVG net, versions claire/sombre, `.ico` intégré à l'exe,
   icône de fenêtre.
2. **Design system** egui : palette, typographie (Segoe UI chargée depuis
   `C:\Windows\Fonts` à l'exécution, repli sur la police egui), espacements,
   icônes (Segoe Fluent Icons / MDL2 si présentes, repli texte), thèmes clair
   et sombre.
3. **Interface** :
   - barre latérale : Favoris, Récents, arbre de dossiers ; glisser-déposer
     d'une fiche vers un dossier ; renommer sur place (F2) ;
   - zone centrale à onglets (fiches ouvertes, éditeur, outils réseau) ;
   - palette Ctrl+K : connexions + actions, recherche floue instantanée
     (tolère fautes et lettres manquantes), Entrée = action principale ;
   - raccourcis : Entrée connecter, F2 renommer, Ctrl+N nouvelle, Ctrl+E
     modifier, Ctrl+D dupliquer, Suppr supprimer (avec confirmation), Ctrl+F
     filtre de l'arbre, Ctrl+W fermer l'onglet, Ctrl+L verrouiller le coffre ;
   - toasts pour chaque action, états vides soignés, confirmations ;
   - rien ne bloque : outils réseau, lancements, coffre (Argon2 ≈ 0,3 s) et
     métriques en tâche de fond ;
   - lanceurs d'outils externes sur une fiche : WinSCP, PuTTY, MobaXterm,
     Wireshark, Angry IP Scanner, Advanced Port Scanner (détectés
     automatiquement, chemin modifiable dans les réglages).
4. **Barre système** (bas) : CPU % + température si Windows l'expose, RAM
   utilisée/total, disque système libre/total, débit réseau ↓/↑ ; rafraîchi
   toutes les 2 s dans un thread.
5. **Import RDM** : `.rdm`/XML, CSV, JSON Hublot/Relais. Écran d'aperçu
   (arborescence, compte, doublons, non reconnues, choix fusionner/ignorer
   les doublons), puis rapport. Mots de passe en clair → coffre chiffré.
6. **README** : bannière + logo, badges, captures réelles clair/sombre,
   schémas Mermaid (crates, parcours de connexion, coffre, import), SVG
   cohérents, sections demandées. Release GitHub avec `hublot.exe`.

## Non-objectifs

- Client RDP intégré, synchronisation multi-postes, partage d'équipe.
- Déchiffrer les mots de passe chiffrés de RDM (`SafePassword`) : impossible
  sans la clé RDM ; ces entrées sont importées sans mot de passe et signalées.
- KeePassXC/Tailscale : pas de lanceur par fiche (ce sont des applis globales) ;
  ils restent lançables depuis la palette si détectés.

## Anti-objectifs (échec même si « ça marche »)

- Un mot de passe écrit en clair dans `data.json`, un log ou le dépôt.
- Une donnée réelle de Pol dans le dépôt.
- Une interface qui gèle (fenêtre « Ne répond pas »).
- Un exe qui exige une installation, des droits admin ou une DLL non système.
- Un look « template egui par défaut ».

## Contraintes

- Exe unique portable ; `data.json` et `vault.bin` à côté de l'exe.
  Compatibilité : le format de `vault.bin` (magic `RLVT`) et de `data.json`
  ne change pas de manière incompatible (nouveaux champs avec `serde(default)`).
- Toolchain GNU + WinLibs, `CARGO_TARGET_DIR=%TEMP%\rt`, sans admin.
- Tests verts et build sans warning à chaque PR. TDD pour le cœur.
- Dépôt privé, commits avec l'adresse noreply GitHub.

## Approches considérées

**Structure de l'interface**
- A. Garder egui + panneaux, réécrire l'app en modules (shell, sidebar, tabs,
  palette, statusbar, theme) — *retenue* : reste sur la base existante,
  exe ~12 Mo, démarrage instantané.
- B. Passer à Tauri/webview : plus de liberté visuelle, mais WebView2 + chaîne
  JS, exe plus lourd, réécriture totale. Écartée.
- C. Slint : beau rendu, mais réécriture totale et licence à vérifier. Écartée.

**Métriques système**
- A. crate `sysinfo` (CPU, RAM, disques, réseau, composants) — *retenue*.
  La température passe par WMI `MSAcpi_ThermalZoneTemperature`, souvent
  refusée sans admin : affichée « — °C » quand absente.
- B. Appels Win32/PDH à la main : plus de code, aucun gain.

**Import XML**
- A. `roxmltree` (DOM lecture seule, sans dépendance) — *retenue* : parcours
  tolérant de tous les éléments `Connection`, quel que soit l'enveloppe
  (`ArrayOfConnection`, `RDMExport/Connections`…).
- B. `quick-xml` + serde : strict, casse au moindre champ inattendu.

**Recherche floue** : algorithme maison de sous-séquence avec bonus
(début de mot, consécutif, préfixe) — quelques dizaines de lignes testées,
pas de dépendance.

## Détails laissés au constructeur

- Palette exacte, tailles, rayon des coins, choix d'icônes.
- Format exact des toasts, durée (≈ 3 s).
- Détection des outils : emplacements usuels (`Program Files`, `Program Files (x86)`,
  `%LOCALAPPDATA%\Programs`) + `PATH`.
- Captures du README : générées par l'app elle-même (`--demo --screenshot
  <fichier> --theme light|dark`) sur des données fictives.

## Correspondance RDM → Hublot

| RDM (`ConnectionType`) | Hublot |
|---|---|
| `RDPConfigured` | RDP |
| `SSHShell`, `Putty`, `SSHTunnel` | SSH |
| `VNC` | VNC |
| `WebBrowser` | Web |
| `PowerShellRemoteConsole`, `PowerShell` | PowerShell |
| `Group` | dossier (pas d'entrée) |
| autres (`Credential`, `Document`, …) | « non reconnue », listée dans l'aperçu |

Champs : `Name`, `Group` (chemin `A\B` → `A/B`), `Url`/`Host`/`HostName`
(avec `hôte:port` éventuel), `Port`, `UserName`/`Username`, `Domain`,
`Password` (clair) → coffre, `SafePassword` → signalé non importable,
`Description`/`Notes` → notes, `IsFavorite`/`Favorite` → favori.
Doublon = même protocole + hôte + port + utilisateur (insensible à la casse).

## Points tranchés après relecture (choix de Claude)

- **Compatibilité** : ni le magic `RLVT` ni la dérivation de clé ne contiennent
  le nom « Relais » ; `data.json` et `vault.bin` gardent leur nom. Le renommage
  est donc pur, sans migration. Le message d'erreur du coffre est le seul texte
  changé.
- **Non-blocage** : les outils réseau tournent déjà dans des threads. Le
  déverrouillage du coffre (Argon2, ≈ 0,3 s) et le lancement des connexions
  passent aussi en tâche de fond, avec un indicateur de chargement.
- **Température** : sysinfo seul ; quand Windows ne l'expose pas sans admin,
  la barre affiche « — °C » avec une infobulle qui l'explique. Pas de pilote
  ni d'outil tiers.
- **Mots de passe au lancement** : inchangé, `cmdkey` pour RDP ; jamais de mot
  de passe dans le fichier `.rdp` temporaire.
- **Doublons à l'import** : « Ignorer » (par défaut) saute le doublon ;
  « Fusionner » garde la fiche existante et ne complète que ses champs vides
  (et son mot de passe s'il n'en a pas) ; « Importer quand même » crée une copie.
- **Captures du README** : l'app se lance avec une fenêtre réelle sur des
  données de démo et s'enregistre elle-même (`ViewportCommand::Screenshot`).
- **Exe final** : copié dans `C:\Users\FRLIUPLO\Apps\Hublot\hublot.exe`
  (dossier durable, hors du dossier de build), cible du raccourci du bureau.
