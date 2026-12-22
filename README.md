<p align="center">
  <img src="docs/assets/banner.svg" alt="Hublot : toutes tes machines, à un Ctrl+K" width="100%">
</p>

<p align="center">
  <a href="../../actions/workflows/ci.yml"><img src="../../actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/plateforme-Windows%2010%20%7C%2011-1A2633?logo=windows" alt="Windows 10 et 11">
  <img src="https://img.shields.io/badge/Rust-egui-B4492A?logo=rust" alt="Rust et egui">
  <img src="https://img.shields.io/badge/installation-aucune-2E8B78" alt="Aucune installation">
  <img src="https://img.shields.io/badge/licence-MIT-5B6B7A" alt="Licence MIT">
</p>

**Hublot** est un gestionnaire de connexions distantes pour Windows : RDP, SSH,
VNC, interfaces web et PowerShell à distance, rangés dans un arbre, retrouvés
au clavier, lancés en un geste. C'est un seul `hublot.exe` **portable** : rien
à installer, pas de droits administrateur, le carnet et le coffre voyagent à
côté de l'exe.

<p align="center">
  <img src="docs/assets/screenshot-dark.png" alt="Hublot en thème sombre : arbre des connexions, fiche d'un serveur et barre système" width="49%">
  <img src="docs/assets/screenshot-light.png" alt="Hublot en thème clair" width="49%">
</p>

## Ce que fait Hublot

| | |
|---|---|
| **Trouver vite** | Palette **Ctrl+K** avec recherche floue (`srvad` trouve `SRV-AD01`), filtre de l'arbre, favoris et récents. |
| **Démarrer** | Au premier lancement, une page présente Hublot, puis un assistant reprend connexions, dossiers et mots de passe de Remote Desktop Manager. À rouvrir dans le menu, « Migrer depuis RDM ». |
| **Rejouer un scan** | Le multi-ping et le scanner gardent tes réglages en modèles (« + Nouveau ») : un clic les relance. |
| **Lancer un groupe** | Clic droit sur un dossier, « Nouveau groupe de lancement… » : coche les connexions, puis un double-clic sur le groupe les ouvre toutes (RDP, web, SSH…). |
| **Ranger** | Dossiers imbriqués, glisser-déposer d'une fiche vers un dossier, renommage sur place avec **F2**, tags et notes. |
| **Se connecter** | Un onglet par entrée : un clic montre la fiche, un double-clic la remplace par la session. RDP (contrôle Bureau à distance de Windows, avec les options d'une fiche RDM), SSH, VNC, PowerShell et Web s'ouvrent **dans Hublot**, côte à côte si tu veux. « Ouvrir en externe » reste possible. |
| **Transférer** | Fichiers SFTP à côté du terminal SSH : parcourir, envoyer, télécharger, renommer, créer, supprimer. |
| **Gérer les serveurs à distance** | Fiches **iLO** et **iDRAC** : la page s'ouvre dans un onglet et les identifiants du coffre (ou de Bitwarden) se remplissent seuls, uniquement à l'adresse de la fiche. Chaque fiche web choisit son navigateur : Hublot, Chrome, Edge, Firefox ou celui de Windows (là, le mot de passe est copié 30 s, à coller). |
| **Garder ses secrets** | Coffre `vault.bin` chiffré par mot de passe maître (Argon2id + XChaCha20-Poly1305), verrouillage auto après 15 min, mot de passe copié tenu hors de l'historique Windows (Win+V) et effacé après 30 s ou à la fermeture. |
| **Reprendre RDM** | Import des exports Remote Desktop Manager (`.rdm`/XML, CSV) avec aperçu et gestion des doublons, puis récupération des mots de passe directement dans RDM, vers le coffre. |
| **Outiller** | Ping, ports TCP, DNS, Wake-on-LAN, sous-réseau, générateur de mots de passe. Tout est intégré : aucun logiciel tiers à installer. |
| **Surveiller le poste** | Barre du bas : CPU (et sa température quand le PC la donne sans droits administrateur, sinon celle de la puce graphique), RAM, disque système, débit réseau entrant et sortant. |
| **Régler chaque fiche comme dans RDM** | Toutes les options RDP en sous-onglets : affichage, ressources locales, programmes (shell alternatif, RemoteApp), expérience, authentification (NLA, Remote Credential Guard, admin restreint), RD Gateway, avancé (agitateur de souris). Statut, expiration, couleur et priorité des fiches. |
| **Surveiller le réseau** | Multi-ping (intervalle réglable, statistiques, courbes) et scanner de plages : équipements, nom, MAC, fabricant, ports ouverts, version des services, titre des pages web, création de fiche en un clic. |
| **Mesurer** | Benchmark intégré aux réglages : six épreuves expliquées, score global (1000 = poste de référence), et cinq optimisations au choix. |
| **Choisir son ambiance** | Onze thèmes : clair, sombre, OLED, couleurs, rétro, contraste élevé, ou calqué sur Windows. |

## Installation portable

1. Télécharge `hublot.exe` depuis la page **Releases** du dépôt.
2. Range-le où tu veux : un dossier perso, une clé USB, un partage.
3. Lance-le. C'est tout.

`data.json` (le carnet) et `vault.bin` (le coffre) sont créés **à côté de
l'exe**. Copier le dossier suffit à tout emporter. L'exe n'utilise que des DLL
système de Windows.

> Tu viens de Relais (l'ancien nom) ? Place `hublot.exe` dans le même dossier
> que `relais.exe` : il reprend `data.json` et `vault.bin` tels quels.

## Raccourcis

| Touches | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Palette : chercher et lancer une connexion ou une action |
| <kbd>Entrée</kbd> | Se connecter à la connexion sélectionnée |
| <kbd>Ctrl</kbd>+<kbd>Entrée</kbd> | Dans la palette : ouvrir la fiche au lieu de se connecter |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | Nouvelle connexion |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> / <kbd>F2</kbd> | Modifier / renommer |
| <kbd>Ctrl</kbd>+<kbd>D</kbd> | Dupliquer |
| <kbd>Suppr</kbd> | Supprimer (avec confirmation) |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Filtrer l'arbre |
| <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Tab</kbd> | Fermer l'onglet / onglet suivant |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Verrouiller le coffre |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | Enregistrer dans l'éditeur |
| Double-clic | Se connecter depuis l'arbre |
| <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>K</kbd> | Palette depuis un terminal ou un bureau VNC (les autres raccourcis vont au serveur) |
| <kbd>Ctrl</kbd>+clic ou clic molette | Ouvrir la fiche dans un nouvel onglet |

<p align="center">
  <img src="docs/assets/palette.png" alt="La palette Ctrl+K : la recherche « prox » trouve les hyperviseurs Proxmox" width="80%">
</p>

## Outils réseau

**Multi-ping** : colle une liste d'adresses (ou ajoute un dossier du carnet),
choisis l'intervalle et le délai d'attente, puis **Démarrer**. Chaque hôte est
pingé dans son propre fil, sans droits administrateur, avec temps, TTL,
compteurs, pourcentage d'échec, derniers succès et échec, et une courbe.
Export CSV.

<p align="center">
  <img src="docs/assets/multiping.png" alt="Multi-ping : tableau des hôtes avec état, temps de réponse, compteurs et courbes" width="80%">
</p>

**Scanner réseau** : une plage par ligne (`192.168.1.0/24`, `10.0.0.1-10.0.0.50`,
`10.0.0.1-50`), une liste de ports (préréglages Courants, Web, Windows). Le
scanner sonde 64 adresses à la fois et liste chaque équipement trouvé avec son
nom, son adresse MAC et son fabricant (sous-réseau local), son temps de réponse
et ses ports ouverts. Un clic crée la fiche (RDP, SSH, Web ou VNC selon les
ports) ou ajoute l'équipement au multi-ping. Il affiche aussi ce que les
services annoncent (version SSH, titre des pages web…), teste les 65 535 ports
d'un équipement et prépare un réveil Wake-on-LAN. Depuis une fiche : **Scanner
les ports**.

<p align="center">
  <img src="docs/assets/scanner.png" alt="Scanner réseau : équipements découverts avec nom, MAC, fabricant et ports ouverts" width="80%">
</p>

## Benchmark

**Réglages › Performances › Lancer le benchmark** : recherche floue, JSON,
arbre des dossiers, génération de fichiers `.rdp`, coffre chiffré (Argon2id
réel) et analyse d'un export RDM, sur des données fictives. Chaque épreuve
donne un score (1000 = poste de référence, plus c'est haut plus c'est rapide),
le score global est leur moyenne géométrique. Le dernier résultat est gardé.
Chaque épreuve dit ce qu'elle mesure et où on le ressent.

Dessous, cinq **optimisations** à cocher une par une : priorité de Hublot, pleine
vitesse en arrière-plan, carte graphique puissante, animations, fréquence des
mesures. Chacune indique ce qu'elle fait et ce qu'elle coûte. Rien n'est activé
d'office, rien ne change dans Windows, et un bouton rend les réglages d'origine.

<p align="center">
  <img src="docs/assets/benchmark.png" alt="Benchmark : score global et score de chaque épreuve" width="80%">
</p>

## Importer ses connexions Remote Desktop Manager

1. Dans RDM : **Fichier › Exporter › Exporter toutes les entrées**, format
   `.rdm` (XML) ou CSV.
2. Dans Hublot : **≡ › Importer des connexions…** (ou <kbd>Ctrl</kbd>+<kbd>K</kbd> « importer »).
3. Vérifie l'aperçu : arborescence, doublons, mots de passe, entrées non reconnues.
   Choisis quoi faire des doublons et, si tu veux, un dossier où tout ranger.
4. **Importer**.
5. Récupère les mots de passe (ci-dessous).

### Récupérer les mots de passe

Un export `.rdm` ne contient que des mots de passe **chiffrés par RDM**
(`SafePassword`), illisibles hors de RDM. Hublot les demande donc à RDM, sur le
même PC, avec le module officiel `Devolutions.PowerShell` :

1. Dans PowerShell 7, installe le module :
   `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force`
2. Dans Hublot : <kbd>Ctrl</kbd>+<kbd>K</kbd> « mots de passe », ou **Réglages › Mots
   de passe**, puis **Récupérer**.

Seules les fiches sans mot de passe sont complétées. Rien n'est écrit en clair :
les mots de passe passent de RDM à la mémoire de Hublot, puis au coffre. Si
plusieurs entrées du même nom ont des mots de passe différents, la fiche est
laissée vide et signalée.

<p align="center">
  <img src="docs/assets/import.png" alt="Aperçu d'import d'un export RDM : synthèse, options de doublons et arborescence" width="80%">
</p>

```mermaid
flowchart LR
    A[Export RDM<br/>.rdm · .xml · .csv] --> B[Lecture tolérante<br/>en tâche de fond]
    B --> C{Aperçu}
    C -->|types reconnus| D[RDP · SSH · VNC<br/>Web · PowerShell]
    C -->|identifiants, documents…| E[Non reconnues<br/>listées, ignorées]
    D --> F{Doublon ?}
    F -->|Ignorer| G[Rien ne change]
    F -->|Compléter| H[Champs vides<br/>de la fiche existante]
    F -->|Nouvelle| I[Fiche ajoutée<br/>dans data.json]
    D -->|mot de passe en clair| J[(Coffre chiffré<br/>vault.bin)]
    D -.->|SafePassword RDM| K[Récupéré dans RDM<br/>après l'import]
```

| RDM | Hublot |
|---|---|
| `RDPConfigured` | RDP |
| `SSHShell`, `Putty`, `SSHTunnel` | SSH |
| `VNC` | VNC |
| `WebBrowser` | Web |
| `PowerShellRemoteConsole` | PowerShell |
| `Group` | Dossier |

## Sécurité

```mermaid
flowchart LR
    M[Mot de passe maître] -->|Argon2id<br/>64 Mio · 3 passes| K[Clé 256 bits<br/>en mémoire seulement]
    K -->|XChaCha20-Poly1305<br/>nonce neuf à chaque écriture| V[(vault.bin)]
    V -->|déverrouillage| S[Mots de passe<br/>effacés de la mémoire<br/>au verrouillage]
```

- Les mots de passe ne sont **jamais** écrits dans `data.json`, dans un journal
  ou dans le fichier `.rdp` : pour RDP, ils vont
  directement au contrôle Bureau à distance ; pour `mstsc`, au Gestionnaire
  d'identification de Windows, nettoyé ensuite.
- SSH : l'empreinte d'un serveur inconnu est affichée avant tout envoi de mot de
  passe ; un serveur dont la clé a changé est refusé.
- Sans le mot de passe maître, le coffre est irrécupérable. Pas de porte dérobée.
- Le coffre se verrouille seul après 15 minutes d'inactivité (<kbd>Ctrl</kbd>+<kbd>L</kbd> pour le faire tout de suite).
- Hôte, utilisateur et domaine sont validés avant tout lancement : une fiche
  importée ne peut pas injecter de commande dans `mstsc`, `ssh`, PowerShell ou
  une commande externe.

## Comment ça marche

```mermaid
flowchart TB
    subgraph app [hublot : l'interface]
        UI[Arbre · onglets · palette<br/>barre système · import]
    end
    subgraph core [hublot-core : la logique, sans interface, testée]
        MOD[Modèle et carnet<br/>data.json]
        VAULT[Coffre chiffré<br/>vault.bin]
        IMP[Import RDM<br/>XML · CSV · JSON]
        FUZ[Recherche floue]
        LAU[Clients SSH, SFTP, VNC<br/>lanceurs externes]
        NET[Outils réseau]
    end
    UI --> MOD & VAULT & IMP & FUZ & LAU & NET
```

Parcours d'une connexion :

```mermaid
sequenceDiagram
    actor Toi
    participant H as Hublot
    participant C as Coffre
    participant W as Windows
    Toi->>H: Entrée sur SRV-AD01
    H->>H: Valide hôte, utilisateur, domaine
    alt coffre verrouillé
        H->>Toi: Mot de passe maître ?
        Toi->>H: ••••••••
        H->>C: Déverrouille (en tâche de fond)
    end
    C-->>H: Mot de passe de la fiche
    H->>W: Contrôle Bureau à distance, dans l'onglet de la fiche
    W-->>Toi: Bureau à distance
```

## Compiler

```powershell
cargo test --workspace
cargo run -p hublot -- --demo          # carnet fictif, rien n'est écrit
cargo build --release                  # -> target\release\hublot.exe
```

Deux chaînes possibles :

- **MSVC** (Build Tools C++ de Visual Studio, demande les droits admin). La CRT
  est liée en statique (`.cargo/config.toml`).
- **GNU, sans droits admin** : `rustup override set stable-x86_64-pc-windows-gnu`
  et un MinGW portable dans le PATH (`winget install BrechtSanders.WinLibs.POSIX.UCRT`,
  qui fournit `dlltool` et `windres` pour l'icône de l'exe).

Si le chemin du projet est très long, Windows (limite de 260 caractères) fait
échouer la compilation : définis `CARGO_TARGET_DIR` vers un dossier court.

Outils de développement :

- `cargo run -p icongen` régénère `assets/hublot.ico` et les PNG à partir des SVG du logo.
- `hublot.exe --demo --theme dark|light --screenshot fichier.png` produit les
  captures de ce README (`--palette "texte"` et `--import fichier` pour les
  autres écrans).

```
crates/
  hublot-core/   logique sans interface : modèle, carnet, coffre, import, recherche, lanceurs, outils
  hublot/        interface egui/eframe, produit hublot.exe
assets/          logo (SVG), icône .ico
docs/            captures, bannière, spécification et plan de la refonte
tools/icongen/   rendu des icônes
```

## Feuille de route

- Import mRemoteNG et KeePass
- Identifiants partagés entre plusieurs fiches, tunnels et rebond SSH
- Journal des connexions, scripts par fiche

## Licence

MIT. Voir [LICENSE](LICENSE).
