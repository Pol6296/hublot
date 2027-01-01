# Ce qui a été essayé, et sur quoi

Cette page sépare ce qui a tourné sur du vrai matériel de ce qui n'a été essayé que sur des serveurs **simulés**. Un essai simulé vérifie les réponses décrites par la documentation du fabricant. Il ne prouve pas que ta version répond pareil.

| Fonction | Essais automatiques | Vrai service |
|---|---|---|
| Proxmox VE | Serveur simulé | **Jamais essayé** |
| vCenter | Serveur simulé | **Jamais essayé** |
| ESXi seul | Serveur simulé | **Jamais essayé** |
| Hyper-V | Hôte simulé | **Jamais essayé** |
| Veeam Backup & Replication | Serveur simulé | **Jamais essayé** |
| NAS Synology et QNAP | Pages de connexion imitées | **Jamais essayé** |
| iLO et iDRAC, page web | Pages de connexion imitées | **Jamais essayé** |
| iLO et iDRAC, santé | Cartes simulées | **Jamais essayé** |
| SSH, SFTP, rebond et tunnels | Serveur SSH de test, sur ce PC | Aucun équipement réel |
| Performances d'un serveur | Windows : ce PC. Linux : serveur SSH de test | **Jamais essayé** à distance |
| VNC | Serveur de test, sur ce PC | Aucun équipement réel |
| Telnet | Serveur simulé, sur ce PC | **Jamais essayé** |
| Port série | Port simulé, et port absent de ce PC | **Jamais essayé** |
| RDP dans un onglet | Port fermé, clavier et curseur, sans bureau distant | Aucun serveur RDP dans les essais |
| OpenVPN | Faux OpenVPN GUI, et tunnel isolé entre deux programmes de ce PC | Aucun VPN de client, aucun ordre donné au vrai OpenVPN GUI |
| Import RDM, mRemoteNG | Fichiers fictifs | Aucun fichier mRemoteNG réel |
| Import KeePass | Bases fictives, et bases d'essai publiques de KeePassXC | Aucune base personnelle |
| Windows Hello | Signataire simulé | **Jamais essayé** |
| Sauvegarde, restauration, carnet chiffré | Fichiers fictifs, dans l'application | Dossiers de ce PC seulement |

## Pannes simulées

Pour Proxmox, vCenter, ESXi et Veeam, les essais couvrent aussi :

- le serveur injoignable, trop lent, ou coupé au milieu ;
- une page d'erreur à la place de la réponse attendue, une réponse vide ou incomplète ;
- un mot de passe refusé, un compte sans droit, une session expirée, un code à deux facteurs ;
- un certificat inconnu ou changé.

Après un mot de passe refusé, Hublot **ne réessaie jamais seul** : il redemande.

## Premier essai sur un vrai serveur

1. Prends un compte en **lecture seule**.
2. Ouvre la fiche et compare la liste avec l'interface du fabricant.
3. Essaie les actions (démarrer, snapshot…) sur une machine sans risque.
4. En cas d'écart, **menu › Journal technique** garde le message, sans mot de passe.
