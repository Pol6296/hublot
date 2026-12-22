# Hublot 0.5 : autonome

## Pourquoi

Retours sur la 0.4 avec un vrai carnet (150 fiches : 116 RDP, 24 SSH, 10 Web) :

1. Windows redemande le mot de passe des fiches importées de RDM.
2. Un double-clic laisse deux onglets pour la même entrée (fiche + session).
3. Hublot renvoie vers des logiciels tiers (Advanced Port Scanner, PuTTY, WinSCP…).
   Il doit faire ce travail lui-même.

## 1. Mots de passe RDM

**Cause.** L'export `.rdm` ne contient que des `SafePassword`, chiffrés par RDM, et
aucun `Password` lisible. Hublot les comptait comme chiffrés mais laissait
importer sans suite : le coffre restait vide.

**Solution.** « Récupérer les mots de passe depuis RDM » : Hublot lance le module
officiel `Devolutions.PowerShell` (PowerShell 7), qui les lit avec les droits RDM
de l'utilisateur.

- Hublot envoie sur l'entrée standard la liste des fiches sans mot de passe
  (nom, dossier) ; seules celles-là sont lues.
- La réponse arrive par la sortie standard, va en mémoire puis dans le coffre.
  Rien sur le disque, rien en argument.
- Correspondance par nom + dossier ; en cas d'homonymes, aucun choix au hasard :
  la fiche est signalée.
- Module absent ou incomplet : la commande d'installation est affichée et copiable.
- L'écran d'import dit clairement combien de mots de passe manqueront, avant et après.

Écarté : déchiffrer `SafePassword` soi-même. Le format est privé et non documenté.

## 2. Un onglet par entrée

- Clic : la fiche. Double-clic : la session prend la place de la fiche, dans le même onglet.
- Clic ou double-clic sur une entrée déjà connectée : retour à sa session.
- Session terminée + double-clic : reconnexion dans le même onglet.

## 3. Remplacer les logiciels externes

| Logiciel | Dans Hublot 0.5 |
|---|---|
| PuTTY, MobaXterm, `ssh.exe` | Client SSH interne (`russh`) : mot de passe du coffre ou de Bitwarden, clés `~/.ssh`, `known_hosts` |
| WinSCP | Fichiers SFTP : parcourir, envoyer, recevoir, renommer, créer, supprimer |
| Advanced Port Scanner, Angry IP Scanner | Scanner interne enrichi : version des services, titre des pages web, scan complet d'un hôte |
| Client VNC | Client VNC interne (RFB 3.8) |
| Windows Terminal | PowerShell à distance dans un onglet |
| `ping.exe` | Ping ICMP natif |
| KeePassXC | Le coffre de Hublot |
| Wireshark, Tailscale | Retirés, sans équivalent : la capture de paquets exige un pilote et des droits administrateur ; Tailscale est un service VPN |

Restent, car fournis par Windows ou demandés : le contrôle Bureau à distance et
`mstsc`, WebView2, `powershell.exe`, et la CLI Bitwarden (facultative).
« Ouvrir en externe » et les modèles de commande restent un choix de l'utilisateur ;
PuTTY n'y est plus proposé.

### Règles de sécurité SSH

- Clé d'hôte inconnue : empreinte SHA-256 affichée, connexion seulement après accord.
- Clé d'hôte changée : connexion refusée, sans bouton pour passer outre.
- Aucun mot de passe n'est envoyé avant la vérification de la clé d'hôte.

## Schéma

Version 6 : `ssh_terminal: "PuTTY"` devient `"WindowsTerminal"`, `tool_paths` et
`vnc_viewer` disparaissent. Copie `data.json.v5.bak` avant migration.

## Bibliothèques ajoutées

`russh` (SSH), `russh-sftp` (SFTP), `tokio` (exigé par les deux), `des` (authentification
VNC), `flate2` (images VNC compressées).

## Hors périmètre

Tunnels SSH, Telnet et port série, encodages VNC Tight/ZRLE.
