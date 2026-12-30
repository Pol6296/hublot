# Proxmox

Une fiche Proxmox ouvre la liste des machines virtuelles et des conteneurs du serveur ou du cluster, sans passer par le navigateur.

![Les machines d'un cluster Proxmox](../img/en/proxmox.png)

## Créer la fiche

1. **+ Nouvelle › Proxmox**.
2. Hôte : l'adresse d'un nœud. Le port 8006 est ajouté si tu n'en mets pas.
3. Utilisateur : avec son domaine, comme `root@pam`. Sans domaine, `@pam` est utilisé.
4. Mot de passe : enregistré dans le coffre ou lié à Bitwarden.

Pour un **jeton d'API**, l'utilisateur est `hublot@pve!nom-du-jeton` et le mot de passe est son secret. La liste et les actions fonctionnent, mais pas les consoles : Proxmox y refuse les jetons. L'interface web demandera une connexion.

La **double authentification** par code (TOTP) est demandée dans l'onglet.

## Certificat

Proxmox a souvent un certificat auto-signé. Hublot montre alors son empreinte SHA-256 et n'envoie rien avant que tu l'acceptes. Elle est enregistrée dans la fiche. Si le certificat change, Hublot s'arrête et te prévient.

Pour comparer, sur le serveur : `openssl x509 -in /etc/pve/local/pve-ssl.pem -noout -fingerprint -sha256`.

## La liste

- Elle se relit toutes les 15 secondes quand l'onglet est visible.
- L'adresse d'une VM vient de l'agent invité QEMU : sans lui, elle reste vide. Celle d'un conteneur est lue directement.
- **Double-clic** : ouvre la fiche RDP ou SSH de la machine, reconnue par son adresse ou son nom dans le même dossier.
- Une fiche qui ressemble mais se trouve dans un autre dossier est proposée au clic droit, jamais ouverte d'office : deux clients peuvent avoir la même adresse.

## Créer les fiches

**Créer les fiches…** liste les machines qui n'en ont pas. Windows est proposé en RDP, le reste en SSH. Coche, choisis le dossier, puis crée.

![Création des fiches manquantes](../img/en/creer-fiches.png)

## Console

**Console** montre l'écran de la machine, même si son réseau est en panne. Elle s'ouvre en navigation privée : rien ne reste dans l'historique.

## Interface web

Le bouton **Interface web** ouvre la page de Proxmox, déjà connectée.

## Démarrer, arrêter, redémarrer

Chaque action demande une confirmation, et Hublot suit l'opération jusqu'à sa fin.

- **Arrêter proprement** et **Redémarrer** passent par le système de la machine.
- **Forcer l'arrêt** revient à débrancher la prise. Garde-le pour une machine bloquée.

## Snapshots

![Les snapshots d'une machine](../img/en/snapshots.png)

Tu peux en créer, y revenir ou les supprimer. Le nom commence par une lettre et n'accepte que des lettres, des chiffres, `-` et `_`.

> Un snapshot n'est pas une sauvegarde. Restaurer efface définitivement tout ce qui a changé depuis.

## Droits nécessaires

| Pour | Droits Proxmox |
|---|---|
| Voir la liste | `VM.Audit`, `Sys.Audit`, `Datastore.Audit` (le rôle `PVEAuditor` les a) |
| Lire l'adresse d'une VM | `VM.Monitor`, ou `VM.GuestAgent.Audit` depuis Proxmox 9 |
| Ouvrir une console | `VM.Console` |
| Démarrer et arrêter | `VM.PowerMgmt` |
| Snapshots | `VM.Snapshot` et `VM.Snapshot.Rollback` |

Avec un compte limité à la lecture, Hublot affiche la liste et le serveur refuse le reste.

> Cette partie a été essayée sur des serveurs simulés. Fais ton premier essai sur une machine sans risque. Voir [ce qui a été essayé](fiabilite.md).
