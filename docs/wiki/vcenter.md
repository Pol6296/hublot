# vCenter et ESXi

Une fiche vCenter fonctionne comme une fiche [Proxmox](proxmox.md) : liste des machines, création des fiches, console, alimentation et snapshots. L'hôte peut être un vCenter ou un ESXi seul.

## Créer la fiche

1. **+ Nouvelle › vCenter**.
2. Hôte : `vcenter.domaine.lan` ou l'adresse d'un ESXi.
3. Utilisateur : `administrator@vsphere.local`, ou `root` pour un ESXi.
4. Mot de passe : dans le coffre ou lié à Bitwarden.

## Différences avec Proxmox

- Hublot utilise l'API SOAP de vSphere (`/sdk`), présente sur vCenter et ESXi.
- L'adresse, le nom et le système viennent de VMware Tools. **Arrêter proprement** et **Redémarrer** en ont besoin aussi.
- Le nom d'un snapshot est libre. Les snapshots sont affichés en arbre.
- **Console** : sur vCenter, elle s'ouvre avec un billet à usage unique. Sur un ESXi, Hublot ouvre la page de la machine dans l'interface web, où tu te connectes.
- **Interface web** : la page de connexion de VMware s'affiche, et Hublot peut la remplir.

> Un ESXi avec la licence gratuite n'autorise que la lecture par l'API : la liste s'affiche, les actions sont refusées.

## Droits nécessaires

| Pour | Droits vSphere |
|---|---|
| Voir la liste | Le rôle « Lecture seule » |
| Ouvrir une console | Machine virtuelle › Interaction › Interaction de console |
| Démarrer et arrêter | Machine virtuelle › Interaction › Mettre sous tension, hors tension, réinitialiser |
| Snapshots | Machine virtuelle › Gestion des snapshots |

> Cette partie a été essayée sur des serveurs simulés. Fais ton premier essai sur une machine sans risque. Voir [ce qui a été essayé](fiabilite.md).
