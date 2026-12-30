# Veeam

Une fiche Veeam montre les travaux de sauvegarde, leur dernier résultat et l'état des dépôts, sans ouvrir la console Veeam.

![Les travaux d'un serveur Veeam](../img/ja/veeam.png)

> Cette partie a été essayée sur des serveurs simulés, pas encore sur un vrai serveur Veeam. Voir [ce qui a été essayé](fiabilite.md).

## Créer la fiche

1. **+ Nouvelle › Veeam**.
2. Hôte : l'adresse du serveur Veeam Backup & Replication. Le port 9419, celui de son API, est ajouté si tu n'en mets pas.
3. Utilisateur : un compte Windows qui a un rôle dans Veeam, comme `SERVEUR\administrateur`.
4. Mot de passe : enregistré dans le coffre ou lié à Bitwarden.

Pour seulement regarder, le rôle **Veeam Backup Viewer** suffit. Il faut Veeam 11 ou plus récent, et le port 9419 ouvert entre ton PC et le serveur.

## Certificat

Veeam a souvent un certificat auto-signé. Hublot montre son empreinte et n'envoie rien avant que tu l'acceptes. Si le certificat change, Hublot s'arrête et te prévient.

## Ce que tu vois

- **Travaux** : état, dernier résultat, dernier et prochain passage. Les travaux en cours, puis en échec, sont en tête.
- **Historique** : les 100 derniers passages, avec le message de Veeam.
- **Dépôts** : espace occupé, en rouge au-delà de 90 %.

Les heures sont celles données par le serveur. La page se relit toutes les 30 secondes quand l'onglet est visible.

## Démarrer, relancer, arrêter

Sélectionne un travail. Chaque action demande une confirmation.

- **Démarrer** : le travail part maintenant, avec ses réglages habituels.
- **Relancer les échecs** : seuls les objets en échec sont repris.
- **Arrêter** : Veeam termine l'objet en cours, puis s'arrête.

## Si la connexion est refusée

Le mot de passe est envoyé une seule fois, pour ne pas bloquer le compte. Corrige-le dans l'onglet, puis dans la fiche. Un compte protégé par la double authentification de Veeam peut être refusé : utilise alors un compte de service.
