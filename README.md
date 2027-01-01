<p align="center">
  <img src="docs/assets/banner.png" alt="Hublot : toutes tes machines, à un Ctrl+K" width="100%">
</p>

<p align="center">
  <a href="../../releases/latest"><b>Télécharger</b></a> &nbsp;
  <a href="#ce-que-fait-hublot">Fonctions</a> &nbsp;
  <a href="#venir-de-remote-desktop-manager">Venir de RDM</a> &nbsp;
  <a href="#sécurité">Sécurité</a> &nbsp;
  <a href="#compiler">Compiler</a>
</p>

<p align="center">
  Wiki :
  <a href="docs/wiki/README.md">français</a> ·
  <a href="docs/wiki/en/README.md">English</a> ·
  <a href="docs/wiki/de/README.md">Deutsch</a> ·
  <a href="docs/wiki/es/README.md">español</a> ·
  <a href="docs/wiki/pt/README.md">português</a> ·
  <a href="docs/wiki/ru/README.md">русский</a> ·
  <a href="docs/wiki/ja/README.md">日本語</a> ·
  <a href="docs/wiki/zh/README.md">中文</a>
</p>

<p align="center">
  <a href="../../actions/workflows/ci.yml"><img src="../../actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

**Hublot** est un gestionnaire de connexions distantes pour Windows 10 et 11.
Tes serveurs sont rangés dans un arbre, retrouvés au clavier et ouverts dans des
onglets, avec leurs mots de passe dans un coffre chiffré. C'est un seul
`hublot.exe` : rien à installer, pas de droits administrateur.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshot-light.png">
    <img src="docs/assets/screenshot-dark.png" alt="Hublot : arbre des connexions, fiche d'un serveur et barre système" width="100%">
  </picture>
</p>

## Démarrer

1. Télécharge `hublot.exe` depuis la page [Releases](../../releases/latest).
2. Range-le où tu veux : un dossier perso, une clé USB, un partage.
3. Lance-le. Une page présente Hublot, puis un assistant propose de reprendre tes
   connexions Remote Desktop Manager.

`data.json` (le carnet) et `vault.bin` (le coffre) sont créés à côté de l'exe :
copier le dossier suffit à tout emporter. `journal.jsonl` (le journal des
connexions) les rejoint à la première connexion, et `hublot.log` garde le journal
technique.

## Ce que fait Hublot

Ces animations montrent le vrai logiciel en mode démo, avec des clients et des
serveurs fictifs.

### Se connecter

RDP, SSH, VNC, Telnet, port série, PowerShell à distance et pages web s'ouvrent **dans Hublot**, un
onglet par entrée, côte à côte si tu veux. Un clic montre la fiche, un
double-clic la remplace par la session. « Ouvrir en externe » reste possible.

- **Palette Ctrl+K** : `srvad` trouve `SRV-AD01`, `client:acme type:ssh` filtre.
- **Diagnostic** : nom, réseau, port, certificat ou clé SSH, identifiants. Hublot dit
  où ça bloque et quoi vérifier, sans jamais envoyer de mot de passe.
- **RDP complet** : affichage, ressources locales, RemoteApp, NLA, passerelle RD
  Gateway, fichiers `.rdp` signés conservés à l'octet près.
- **SFTP** à côté du terminal SSH : parcourir, envoyer, télécharger, ou glisser des
  fichiers depuis l'Explorateur.
- **iLO et iDRAC** : la page s'ouvre et les identifiants se remplissent, seulement
  à l'adresse de la fiche. L'avertissement de certificat peut être levé fiche par
  fiche.
- **Santé d'un serveur** : disques, RAID, alimentations, ventilateurs et températures lus
  dans l'iLO ou l'iDRAC, à la demande.
- **Performances d'un serveur**, sur sa fiche : processeur, mémoire, disques et réseau, avec les
  détails techniques. Windows par WMI, Linux par SSH, sans rien installer.
- **Telnet et port série** : la console d'un switch dans un onglet, avec le signal Break.
- **NAS Synology et QNAP** : l'identifiant et le mot de passe sont saisis sur leurs
  deux pages, et envoyés une seule fois pour ne pas te faire bloquer.
- **OpenVPN** : une fiche ouvre le profil du client par OpenVPN GUI et montre s'il est
  vraiment connecté. Hublot ne connaît ni l'identifiant ni le contenu du profil.
- **Navigateur au choix** pour chaque fiche web : Hublot, Chrome, Edge, Firefox ou
  celui de Windows.

<p align="center">
  <img src="docs/assets/session.gif" alt="Animation : Ctrl+K, proxmox-01, Entrée ; le terminal SSH s'ouvre, une commande enregistrée part d'un clic, puis l'onglet est glissé à côté d'une fiche" width="100%">
</p>

- **Onglets sans ménage** : tu te déconnectes, l'onglet se ferme. Le réseau coupe,
  Hublot réessaie cinq fois au plus, jamais après un mot de passe refusé.
- **Commandes SSH enregistrées** : un bouton par commande au-dessus du terminal,
  un clic l'exécute. La même commande peut partir vers plusieurs serveurs, après
  confirmation.
- **Reprise des sessions** : au démarrage, Hublot propose de rouvrir celles de la dernière
  fois, au choix.
- **Rebond SSH** : un SSH, un RDP ou une page web joignable seulement depuis un
  autre serveur s'ouvre en choisissant ce serveur dans la fiche.

### Piloter Proxmox, vCenter et Hyper-V

Une fiche Proxmox, vCenter, ESXi ou Hyper-V affiche les machines virtuelles, leur état et
leur charge. Un double-clic ouvre la fiche RDP ou SSH de la machine.

- **Console** dans un onglet, même si le réseau de la machine est en panne.
- **Démarrer, arrêter, redémarrer, snapshots**, toujours avec une confirmation.
- **Créer les fiches** manquantes à partir des machines trouvées.
- **Certificat inconnu** montré avant tout envoi du mot de passe.

<p align="center">
  <img src="docs/assets/proxmox.gif" alt="Animation : machines d'un cluster Proxmox, fenêtre des snapshots, puis création des fiches manquantes" width="100%">
</p>

Cette partie a été essayée sur des serveurs simulés, pas encore sur un vrai
Proxmox, vCenter, ESXi ou Hyper-V.

### Surveiller les sauvegardes Veeam

Une fiche Veeam affiche les travaux, leur dernier résultat, l'historique et la place
restante des dépôts. Démarrer, relancer ou arrêter un travail demande une
confirmation.

<p align="center">
  <img src="docs/assets/veeam.gif" alt="Animation : travaux, historique et dépôts d'un serveur Veeam, puis confirmation avant de relancer un travail" width="100%">
</p>

Veeam et les NAS ont été essayés sur des serveurs simulés, pas encore sur de vrais
équipements. C'est aussi le cas de Telnet, du port série, de la santé iLO et iDRAC et de Windows Hello. Le wiki détaille [ce qui a été essayé, et sur quoi](docs/wiki/fiabilite.md).

### Voir l'état de chaque client

Le **tableau de bord** réunit ce que Hublot sait déjà : serveurs injoignables,
sauvegardes en échec, machines éteintes, certificats web qui vont expirer, dernières visites. Chaque information a son
âge, et une donnée absente n'est pas montrée comme une erreur.

<p align="center">
  <img src="docs/wiki/img/tableau.png" alt="Le tableau de bord : une carte par client fictif, avec l'âge de chaque relevé" width="100%">
</p>

### Ne rien perdre

Les sauvegardes planifiées sont relues et comparées à l'original. La barre du bas
avertit si la dernière manque, échoue, date trop ou est abîmée. **Faire un essai** relit
tout, coffre compris, sans rien remplacer. Restaurer garde d'abord une copie de l'état actuel.

### Ajouter une fiche

**+ Nouvelle**, choisis le type, remplis l'adresse et le compte, puis
<kbd>Ctrl</kbd>+<kbd>S</kbd>. La fiche apparaît dans le dossier du client. Un clic
droit dans le vide de l'arbre permet aussi d'ajouter une connexion ou un dossier.
Chaque fiche porte le logo de son type ou de son constructeur, sans rien régler.

### Ranger l'arbre à ton idée

Glisse une fiche ou un dossier au-dessus, en dessous ou dedans : un trait montre où
il se posera. <kbd>Maj</kbd>+clic choisit plusieurs fiches, à déplacer, ouvrir ou
supprimer ensemble. **Modifier** change aussi leur compte, leur port ou leurs étiquettes d'un
coup, avec un aperçu et une annulation. Un dossier entier se supprime après la liste de ce qui part.

<p align="center">
  <img src="docs/assets/fiche.gif" alt="Animation : création d'une fiche Synology, du menu Nouvelle à la fiche enregistrée" width="100%">
</p>

### Choisir sa colonne de gauche

Trois présentations, dans **Réglages › Apparence** : **Classique**, **Compact** pour voir
le plus de fiches, **Confort** avec l'adresse et un bouton pour se connecter. Un repère
montre les fiches ouvertes dans un onglet, et lequel est affiché.

<p align="center">
  <img src="docs/wiki/img/colonnes.png" alt="Les trois présentations de la colonne de gauche, avec un carnet fictif" width="100%">
</p>

### Régler un client une seule fois

- **Page client** : contacts, numéro de contrat et consignes, à un clic de chaque fiche.
- **Inventaire** : la liste des serveurs d'un client, à imprimer ou à envoyer, sans compte
  ni mot de passe.
- **Comptes partagés** : un compte administrateur sert à toutes les fiches du
  client. Tu changes le mot de passe à un seul endroit. Hublot repère les comptes
  répétés et propose de les regrouper.
- **Réglages du dossier** : compte, domaine, passerelle et options RDP, repris par
  les fiches du dossier pour ce qu'elles ne précisent pas. Clic droit sur le
  dossier, « Réglages du dossier… ».
- **VPN du client** : ouvert avant la connexion, coupé après la dernière session.
  VPN de Windows, ou commande d'un autre programme.

<p align="center">
  <img src="docs/assets/dossier.png" alt="Réglages du dossier d'un client : compte partagé, domaine et passerelle RDP" width="100%">
</p>

### Lancer un client entier

Un **groupe de lancement** se range dans le dossier du client. Clic droit sur le
dossier, « Nouveau groupe de lancement… », coche les fiches : un double-clic
ouvre ensuite les bureaux, les pages web et les terminaux d'un coup.

<p align="center">
  <img src="docs/assets/groupe.png" alt="Éditeur d'un groupe de lancement : fiches cochées et ordre d'ouverture" width="100%">
</p>

### Surveiller et explorer le réseau

Tout est intégré, sans logiciel tiers. Seule l'application d'un profil réseau demande
les droits administrateur, au moment voulu.

- **Multi-ping** : temps, TTL, pourcentage d'échec et courbe pour chaque hôte.
  Notification de Windows quand un hôte tombe ou revient, même Hublot réduit. Export CSV.
- **Scanner** : équipements de plusieurs plages à la fois, avec nom, adresse MAC,
  fabricant, ports ouverts et version des services. Ports les plus utilisés, ou les
  65 535. Un clic en fait une fiche.
- **Comparer deux scans** : équipements apparus ou disparus, ports ouverts ou fermés.
- **État en direct** : une pastille par fiche dit si le serveur répond. Au choix,
  dossier par dossier.
- **Modèles** : enregistre un réglage, relance-le d'un clic.
- **Traceroute** : chaque saut vers un serveur, avec son nom et ses pertes. Export CSV.
- **Outils rapides**, dans un onglet à côté des connexions : ping, ports, DNS, Wake-on-LAN, sous-réseau, mot de passe.
- **Profils réseau** : adresse, passerelle et DNS d'une carte changés en un clic, avec DHCP, DNS
  Google et DNS Cloudflare déjà prêts. Hublot montre l'avant et l'après, vérifie le résultat
  et sait revenir en arrière.

<p align="center">
  <img src="docs/assets/outils.gif" alt="Animation : onglet Outils, scanner réseau avec les ports les plus utilisés, puis multi-ping" width="100%">
</p>

<p align="center">
  <img src="docs/assets/multiping.png" alt="Multi-ping : état, temps de réponse, compteurs et courbes" width="49%">
  <img src="docs/assets/scanner.png" alt="Scanner réseau : équipements découverts avec leurs ports ouverts" width="49%">
</p>

### Savoir qui s'est connecté

Le **journal des connexions** note qui, quand et combien de temps. Filtre par
client et par période, puis exporte en CSV. **Rapport d'intervention** en fait une page à
envoyer au client : dates, durées et serveurs, sans adresse ni compte. Une connexion ouverte hors de Hublot est notée aussi,
mais seule la durée de `mstsc` peut être suivie.

<p align="center">
  <img src="docs/assets/journal.png" alt="Journal des connexions : début, durée, dossier, compte et utilisateur Windows" width="100%">
</p>

### Comprendre un problème

Le **journal technique** garde les actions, les erreurs et les plantages, avec
l'heure. Aucun mot de passe n'y entre, et sa taille est limitée à 4 Mo. Menu ›
Journal technique, filtre « Erreurs et plantages ».

### Garder ses secrets et ses données

- **Bilan des mots de passe** : le score de chacun, et ceux inchangés depuis plus
  d'un an, sur tout le carnet et sans rien envoyer.
- **Coffre** chiffré par un mot de passe maître, verrouillé seul après le
  délai de ton choix et quand tu verrouilles Windows.
- **Windows Hello**, au choix : le coffre s'ouvre par empreinte, visage ou code PIN. Coupé au
  départ, et le mot de passe maître marche toujours.
- **Bitwarden** : identifiants fournis par la CLI officielle `bw`, gardés en mémoire.
- **Anciens mots de passe** : les cinq précédents de chaque fiche, avec leur date.
- **Suppression annulable** : un bouton ou Ctrl+Z remet fiches et mots de passe, jusqu'à la
  suppression suivante ou la fermeture.
- **Mode discret** : un bouton cache les noms de clients et les adresses pendant un partage
  d'écran.
- **Mot de passe affiché** : sur demande, 30 secondes au plus, coffre ouvert.
- **Mot de passe copié** : absent de l'historique Windows (Win+V), effacé après 30 s.
- **Sauvegardes planifiées** vers un ou plusieurs dossiers, chacun avec sa fréquence
  et son nombre de copies.
- **Restauration** en un clic : choisis une date, l'état actuel est copié avant.

### Rester à jour

Au démarrage, Hublot regarde sur GitHub si une version stable plus récente existe. Il
l'annonce en bas à gauche, montre les nouveautés, et ne l'installe que si tu le demandes.

<p align="center">
  <img src="docs/wiki/img/mise-a-jour.png" alt="La nouvelle version, ses notes et le bouton Installer" width="80%">
</p>

### Régler Hublot à sa main

Onze thèmes, panneaux déplaçables, icônes et couleurs par fiche. Le benchmark
explique chaque épreuve, et cinq optimisations annoncent ce qu'elles font et ce
qu'elles coûtent avant que tu les coches.

<p align="center">
  <img src="docs/assets/themes.gif" alt="Animation : le thème change d'un clic, clair, OLED, lagon, nuit polaire, rétro" width="49%">
  <img src="docs/assets/benchmark.png" alt="Réglages, Performances : score du benchmark expliqué" width="49%">
</p>

### Dans ta langue

Français, anglais, allemand, espagnol, portugais, russe, japonais et chinois : les
écrans et tout le wiki. Hublot demande la langue au premier démarrage, puis elle se
change dans Réglages › Apparence, sans redémarrer.

### Apprendre à s'en servir

Le **wiki** explique chaque fonction, captures à l'appui. Il est dans Hublot (F1,
sans connexion) et [sur GitHub](docs/wiki/README.md), avec le même texte. Juste en dessous dans le
menu, les [notes de version](docs/wiki/versions.md) disent ce que chaque version a
changé, depuis la première.

## Raccourcis

<details>
<summary>Voir les raccourcis clavier et souris</summary>

| Touches | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Palette : chercher et lancer une connexion ou une action |
| <kbd>F1</kbd> | Ouvrir le wiki |
| <kbd>Entrée</kbd> | Se connecter à la connexion sélectionnée |
| <kbd>Ctrl</kbd>+<kbd>Entrée</kbd> | Dans la palette : ouvrir la fiche au lieu de se connecter |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | Nouvelle connexion |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> / <kbd>F2</kbd> | Modifier / renommer |
| <kbd>Ctrl</kbd>+<kbd>D</kbd> | Dupliquer |
| <kbd>Suppr</kbd> | Supprimer (avec confirmation) |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Annuler la dernière suppression |
| <kbd>Maj</kbd>+clic | Choisir plusieurs fiches ; <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+clic en ajoute ou en retire une |
| <kbd>Alt</kbd>+<kbd>↑</kbd> / <kbd>Alt</kbd>+<kbd>↓</kbd> | Monter / descendre la fiche dans l'arbre |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Filtrer l'arbre |
| <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Tab</kbd> | Fermer l'onglet / onglet suivant |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Verrouiller le coffre |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | Enregistrer dans l'éditeur |
| Double-clic | Se connecter depuis l'arbre |
| <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>K</kbd> | Palette depuis un terminal ou un bureau VNC (les autres raccourcis vont au serveur) |
| <kbd>Ctrl</kbd>+clic ou clic molette | Ouvrir la fiche dans un nouvel onglet |

</details>

## Venir de Remote Desktop Manager

Trois étapes, que Hublot affiche au premier démarrage et dans **≡ › Migrer depuis RDM…** :

1. **Exporter depuis RDM, sans chiffrer le fichier** : **Fichier › Exporter › Exporter
   le coffre (.rdm)**, « Inclure les identifiants » coché, « Chiffrer avec la clé
   maîtresse » **décoché**. Supprime ce fichier une fois l'import fini.
2. **Importer ce fichier dans Hublot** : vérifie l'aperçu, puis **Importer**. Hublot
   reconnaît un fichier chiffré et dit quoi refaire.
3. **Récupérer les mots de passe** (ci-dessous). C'est une étape à part : l'export ne
   suffit pas. Hublot la rappelle jusqu'au dernier mot de passe manquant.

### Récupérer les mots de passe

Même avec les identifiants, un export `.rdm` ne contient que des mots de passe **chiffrés par RDM**
(`SafePassword`), illisibles hors de RDM. Hublot les demande donc à RDM, sur le
même PC, avec le module officiel `Devolutions.PowerShell` :

1. Dans PowerShell 7.6 ou plus récent, installe le module :
   `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force`
2. Dans Hublot : <kbd>Ctrl</kbd>+<kbd>K</kbd> « mots de passe », ou **Réglages › Mots
   de passe**, puis **Récupérer**.

Seules les fiches sans mot de passe sont complétées. Rien n'est écrit en clair :
les mots de passe passent de RDM à la mémoire de Hublot, puis au coffre. Si
plusieurs entrées du même nom ont des mots de passe différents, la fiche est
laissée vide et signalée.

<p align="center">
  <img src="docs/assets/import.png" alt="Aperçu d'import d'un export RDM : synthèse, doublons et arborescence" width="100%">
</p>

<details>
<summary>Ce que devient chaque entrée</summary>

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

</details>

## Venir de mRemoteNG

Importe directement `confCons.xml` (dans `%APPDATA%\mRemoteNG`). Dossiers, adresses,
comptes et passerelles sont repris. Les mots de passe, chiffrés par mRemoteNG, ne le sont
pas : l'aperçu dit combien, et liste les réglages laissés de côté.

## Venir de KeePass

Choisis ta base `.kdbx`, saisis son mot de passe et son fichier-clé si elle en a un : les
groupes deviennent des dossiers et les mots de passe vont droit dans le coffre, sans
fichier en clair.

## Hublot et RDM : performances

Mesures du 25 décembre 2026 sur le même PC : Core i7-11800H, 32 Go de mémoire,
Windows 11. Chaque logiciel a été lancé cinq fois de suite. Le tableau donne la
médiane, avec le minimum et le maximum.

| | Hublot 0.14.0 | Remote Desktop Manager 2027.1.8 |
|---|---|---|
| Fenêtre principale affichée | **0,6 s** (0,6 à 1,1) | 1,4 s (1,4 à 7,4) |
| Temps processeur, 30 s après le lancement | **1,3 s** (1,2 à 2,1) | 8,0 s (7,2 à 10,6) |
| Mémoire au repos | **188 Mo** (186 à 189) | 322 Mo (307 à 323) |
| Processeur au repos | 0,03 % | 0,13 % |
| Place sur le disque | **31 Mo**, 1 fichier | 1 023 Mo, 1 125 fichiers |

À lire avec ces limites :

- Aucune session n'était ouverte : la vitesse d'un bureau à distance n'est pas comparée.
- Hublot avait 152 fiches et pas de coffre. RDM utilisait sa base habituelle et
  affichait une boîte de dialogue au démarrage, laissée ouverte pendant la mesure.
- La fenêtre de RDM occupait tout l'écran, celle de Hublot 1180 × 740.
- « Fenêtre affichée » ne veut pas dire que tout est chargé derrière.
- RDM fait bien plus de choses que Hublot, ce qui explique une partie de l'écart.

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
- **Carnet chiffré, au choix** : `data.json`, `journal.jsonl`, `scans.json`, `releves.json` et
  `layout.json`, avec une clé rangée dans le coffre. Mot de passe maître perdu, carnet perdu.
- Sans ce réglage, ces fichiers ne sont **pas chiffrés**. `hublot.log` ne l'est jamais. Ils
  contiennent les noms de serveurs, les adresses, les comptes et tes commandes SSH. N'écris pas de mot de passe dans
  une commande.
- SSH : l'empreinte d'un serveur inconnu est affichée avant tout envoi de mot de
  passe ; un serveur dont la clé a changé est refusé.
- Sans le mot de passe maître, le coffre est irrécupérable. Pas de porte dérobée.
- Le coffre se verrouille seul après 3 heures sans activité, délai réglable ou désactivable, et
  quand tu verrouilles Windows (<kbd>Ctrl</kbd>+<kbd>L</kbd> pour le faire tout de suite).
- **Mise à jour** : le fichier téléchargé est contrôlé avec l'empreinte SHA-256 publiée par
  GitHub avant d'être installé, et jamais lancé s'il diffère. L'exe n'est pas signé : ce
  contrôle ne protège pas d'un compte GitHub volé.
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
        IMP[Import RDM, mRemoteNG, KeePass<br/>XML · KDBX · CSV · JSON]
        FUZ[Recherche floue]
        LAU[Clients SSH, SFTP, VNC, Telnet, série<br/>lanceurs externes]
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
- `python tools/logos/build.py` (avec `fonttools`) régénère `assets/logos.ttf`, la police des logos.
- `hublot.exe --demo --theme dark|light --screenshot fichier.png` produit les
  captures de ce README (`--palette "texte"`, `--import fichier`, `--tools`,
  `--dialog groupe`… pour les autres écrans).

```
crates/
  hublot-core/   logique sans interface : modèle, carnet, coffre, import, recherche, lanceurs, outils
  hublot/        interface egui/eframe, produit hublot.exe
assets/          logo (SVG), icône .ico, police des logos
docs/            wiki (embarqué dans l'exe), captures, plans et audit de l'interface
tools/icongen/   rendu des icônes
tools/logos/     logos des constructeurs et fabrication de leur police
```

## Licence

MIT. Voir [LICENSE](LICENSE).

Les logos des constructeurs viennent de [Simple Icons](https://simpleicons.org) (CC0),
sauf SSH, VNC, iLO, HPE, Aruba, Sophos, vCenter, ESXi et Hyper-V, dessinés pour Hublot :
ce ne sont pas les logos officiels. Les marques appartiennent à leurs
propriétaires, qui ne sont pas liés à ce projet.
