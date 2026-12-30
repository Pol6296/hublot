# OpenVPN

Une fiche **OpenVPN** ouvre le profil d'un client, par exemple « VPN Armateur », depuis Hublot. C'est **OpenVPN GUI** qui établit la connexion et demande l'identifiant.

![Une fiche OpenVPN : état du VPN et bouton pour se déconnecter](../img/de/openvpn.png)

## Ce qu'il faut

- **OpenVPN GUI**, installé avec OpenVPN pour Windows. Hublot n'installe rien et ne touche pas à ses réglages.
- Le profil `.ovpn` **déjà importé** dans OpenVPN GUI : il apparaît dans son menu.

> **OpenVPN Connect** n'est pas pris en charge : ce programme ne documente aucun moyen d'ouvrir un profil précis depuis un autre logiciel.

## Créer la fiche

1. **+ Nouvelle › OpenVPN**, puis donne un nom et un dossier.
2. **Profil** : choisis-le dans la liste, ou par **Fichier…** s'il est déjà dans les dossiers d'OpenVPN GUI.
3. **Enregistrer**.

Hublot ne garde que le **nom** du profil. Il ne lit pas le fichier `.ovpn`, ne le copie pas et ne le modifie pas. L'identifiant et le mot de passe restent dans OpenVPN GUI.

Si plusieurs OpenVPN GUI sont installés, choisis lequel utiliser dans **Réglages › Connexions › OpenVPN**. Son chemin peut aussi y être indiqué à la main.

## L'état affiché

| État | Sur quoi Hublot s'appuie |
|---|---|
| Déconnecté | Aucun programme OpenVPN n'utilise le journal de ce profil |
| Connexion en cours | OpenVPN tourne, sans avoir confirmé le tunnel, ou se reconnecte |
| Connecté | Le journal du profil dit que le tunnel est établi |
| Déconnexion en cours | L'ordre est donné, OpenVPN n'a pas encore fini |
| Échec | OpenVPN GUI a refusé, ou OpenVPN s'est arrêté avant la fin |
| État inconnu | Le journal n'est pas lisible. Hublot ne devine pas |

« Connecté » veut dire que le tunnel est établi. Un serveur du client peut quand même être arrêté : lance alors [Diagnostiquer](diagnostic.md) sur sa fiche.

## Bon à savoir

- Un double-clic de trop ne relance rien : un profil connecté, ou en cours de connexion, est laissé tel quel.
- **Se déconnecter** ne coupe que ce profil. Tes autres VPN restent ouverts, et fermer Hublot ne coupe rien.
- Dans un **groupe de lancement**, place la fiche OpenVPN en premier : Hublot attend la fin de la connexion avant d'ouvrir les suivantes.
- Pour ouvrir et couper un VPN tout seul avec les sessions d'un client, voir [VPN du client](clients.md).

> Cette fonction a été essayée avec un faux OpenVPN GUI et un tunnel OpenVPN isolé sur un seul PC. Elle ne l'a pas encore été avec un vrai VPN de client, voir [Ce qui a été essayé](fiabilite.md).
