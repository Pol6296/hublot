# Fiches

Une fiche décrit une connexion. **+ Nouvelle** propose seize types : RDP, SSH, VNC, [Telnet, Port série](telnet.md), PowerShell, [OpenVPN](openvpn.md), Web, iLO, iDRAC, Proxmox, vCenter, [Hyper-V](hyperv.md), Veeam, Synology et QNAP.

![L'éditeur d'une fiche](img/editeur.png)

## Champs principaux

| Champ | À savoir |
|---|---|
| Nom | Obligatoire. Affiché dans l'arbre et sur l'onglet |
| Hôte | Nom DNS, adresse IPv4 ou IPv6, ou adresse web |
| Port | Rempli selon le type : RDP 3389, SSH 22, VNC 5900, Web 443, PowerShell 5985 |
| Dossier | `/` sépare les niveaux, par exemple `Clients/Acme` |
| Utilisateur et domaine | Vides, ils peuvent venir du dossier ou d'un compte partagé |
| Identifiants | Voir ci-dessous |
| Ouverture | Intégrée (onglet de Hublot) ou Externe (programme de Windows) |

## Identifiants

- **Mot de passe enregistré** : chiffré dans le [coffre](coffre.md).
- **Toujours demander le mot de passe** : rien n'est enregistré.
- **Aucun** : Hublot ne fournit rien.
- **Compte partagé** : celui choisi dans la liste, voir [Clients et dossiers](clients.md).
- **Bitwarden** : l'élément lié passe avant le coffre, voir [Bitwarden](bitwarden.md).

L'éditeur donne un **score** au mot de passe, de 0 à 4 (faible, moyen ou fort), estime le temps nécessaire pour le deviner et propose des améliorations. Le score ne dépend que de ce mot de passe. Tout se passe sur ce PC, sans réseau, voir [Coffre et bilan](coffre.md).

## Organisation

- **Étiquettes** : des mots séparés par des virgules, retrouvés par la recherche.
- **Statut** : Normal, En maintenance, Hors service ou Verrouillé, avec un message. « Verrouillé » empêche la connexion.
- **Date d'expiration** : `AAAA-MM-JJ`. Une fiche expirée affiche un avertissement avant la connexion.
- **Priorité** : les plus grandes en premier, dans un dossier que tu n'as pas rangé à la main.
- **Titre de l'onglet** : remplace le nom sur l'onglet.

## Modifier plusieurs fiches

Choisis des fiches dans la colonne de gauche, avec Maj ou Ctrl+Maj, puis clic droit › **Modifier les … connexions…**. Un clic droit sur un dossier le propose pour tout son contenu.

![La fenêtre de modification groupée](img/plusieurs.png)

1. Coche seulement ce qui doit changer. Le reste ne bouge pas.
2. **Aperçu** liste chaque fiche, l'ancienne valeur et la nouvelle. Les fiches qui n'acceptent pas un réglage sont laissées telles quelles, avec la raison.
3. **Appliquer** enregistre tout en une fois : tout passe, ou rien ne change.

**Annuler la modification** remet tout, mots de passe compris, tant que Hublot est ouvert et qu'aucune de ces fiches n'a changé depuis. Tu la retrouves aussi avec Ctrl+K.

## Logo, icône et couleur

Chaque fiche porte le logo de son type : Windows pour le RDP, SSH, VNC, PowerShell, iLO, iDRAC, Proxmox, vCenter, ESXi, Veeam, Synology, QNAP ou OpenVPN. Un RDP vers une console **Hyper-V**, ou dont le nom contient « Hyper-V », prend le logo Hyper-V.

Une fiche **Web** ordinaire prend celui du constructeur nommé dans son titre : « FortiGate Lyon », « Aruba Central », « Sophos siège » ou « UniFi ». Une adresse sur le port 4444, celui de la console Sophos, prend le logo Sophos. Sinon, c'est un globe.

Pour en changer : **Modifier**, onglet **Interface**. Les autres logos sont sous les icônes. La première case remet le logo automatique. Les dossiers peuvent prendre les mêmes logos.

Aruba, HPE, vCenter, ESXi, Hyper-V, SSH, VNC, iLO et Sophos ont un repère **dessiné pour Hublot**, car leur logo officiel n'est pas librement redistribuable. Les autres viennent de Simple Icons. Tous sont dans l'exe : rien n'est téléchargé.

![Le choix d'une icône ou d'un logo](img/logos.png)

Choisis une icône du jeu intégré ou importe une image PNG, SVG ou ICO de 2 Mio au plus. Elle est copiée dans `icons/`, à côté de `hublot.exe`. La couleur se prend dans la palette ou au choix. Les dossiers ont les mêmes réglages, par un clic droit.

## Performances du serveur

La fiche d'un serveur RDP, PowerShell ou SSH montre son processeur, sa mémoire, son disque le plus rempli et son réseau. **Détails techniques** ajoute les programmes les plus actifs, l'activité des disques, les cartes réseau et la version exacte du système.

![Les performances d'un serveur, sur sa fiche](img/performances.png)

- Windows est lu par WMI : il faut un compte **administrateur** du serveur, et la règle « Infrastructure de gestion Windows (WMI) » ouverte dans son pare-feu. Linux est lu par SSH, avec le compte de la fiche ; ouvre une session une première fois pour accepter la clé du serveur.
- Rien n'est installé sur le serveur. La lecture se fait toutes les 3 secondes, **seulement tant que la fiche est à l'écran**.
- Un compte refusé n'est jamais renvoyé tout seul : **Lire les performances** réessaie.
- Derrière un VPN, les mesures arrivent quand une session l'utilise. À travers un rebond SSH, seul Linux se lit. À travers une passerelle RDP, rien.
- **Réglages › Connexions** permet de ne lire que sur un clic.

> Essayé sur ce PC et sur des serveurs simulés seulement, voir [Ce qui a été essayé](fiabilite.md).

## Voir le mot de passe

**Afficher**, à côté du mot de passe, le montre en clair sur la fiche ou dans l'éditeur. Coffre verrouillé, Hublot demande d'abord le mot de passe maître.

- Il se masque seul au bout de 30 secondes, quand le coffre se verrouille, ou avec **Masquer**.
- Une fiche qui utilise un compte partagé montre celui du compte.
- Pour t'en servir ailleurs, préfère **Copier le mot de passe** : ce que tu sélectionnes à la main dans l'éditeur entre dans l'historique de Windows.

## Anciens mots de passe

Quand un mot de passe change, le coffre garde les cinq précédents, avec la date du changement. **… anciens**, à côté du mot de passe, les liste : tu peux en afficher ou en copier un, ou **Tout effacer…**. Supprimer la fiche les efface aussi.

## Mot de passe copié

**Copier le mot de passe** le met au presse-papiers pendant 30 secondes. Il n'entre pas dans l'historique de Windows (Win+V) ni dans sa synchronisation.
