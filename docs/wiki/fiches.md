# Fiches

Une fiche décrit une connexion. **+ Nouvelle** propose neuf types : RDP, SSH, VNC, PowerShell, Web, iLO, iDRAC, Proxmox et vCenter.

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

L'éditeur mesure la **robustesse** du mot de passe (faible, moyen ou fort), estime le temps nécessaire pour le casser, donne des conseils et signale s'il sert déjà ailleurs. Tout se passe sur ce PC, sans réseau.

## Organisation

- **Étiquettes** : des mots séparés par des virgules, retrouvés par la recherche.
- **Statut** : Normal, En maintenance, Hors service ou Verrouillé, avec un message. « Verrouillé » empêche la connexion.
- **Date d'expiration** : `AAAA-MM-JJ`. Une fiche expirée affiche un avertissement avant la connexion.
- **Priorité** : les plus grandes en premier, dans un dossier que tu n'as pas rangé à la main.
- **Titre de l'onglet** : remplace le nom sur l'onglet.

## Logo, icône et couleur

Chaque fiche porte le logo de son type : Windows pour le RDP, SSH, VNC, PowerShell, iLO, iDRAC, Proxmox, VMware, Veeam, Synology ou QNAP.

Une fiche **Web** ordinaire prend celui du constructeur nommé dans son titre : « FortiGate Lyon », « Sophos siège » ou « UniFi ». Une adresse sur le port 4444, celui de la console Sophos, prend le logo Sophos. Sinon, c'est un globe.

Pour en changer : **Modifier**, onglet **Interface**. Les autres logos sont sous les icônes. La première case remet le logo automatique.

![Le choix d'une icône ou d'un logo](img/logos.png)

Choisis une icône du jeu intégré ou importe une image PNG, SVG ou ICO de 2 Mio au plus. Elle est copiée dans `icons/`, à côté de `hublot.exe`. La couleur se prend dans la palette ou au choix. Les dossiers ont les mêmes réglages, par un clic droit.

## Mot de passe copié

**Copier le mot de passe** le met au presse-papiers pendant 30 secondes. Il n'entre pas dans l'historique de Windows (Win+V) ni dans sa synchronisation.
