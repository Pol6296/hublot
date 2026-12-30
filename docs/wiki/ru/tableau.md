# Tableau de bord

**Menu › Tableau de bord** montre une carte par client : ce que Hublot sait déjà, et depuis quand.

![Le tableau de bord](../img/ru/tableau.png)

> Ouvrir cette page n'envoie rien sur le réseau. Elle relit ce que Hublot a vu pour la dernière fois.

| Ligne | D'où vient l'information |
|---|---|
| Serveurs | L'[état en direct](clients.md), s'il est activé pour le dossier |
| Un hyperviseur | La dernière lecture de sa fiche [Proxmox](proxmox.md) ou [vCenter](vcenter.md) |
| Un serveur Veeam | La dernière lecture de sa fiche [Veeam](veeam.md) |
| Dernières visites | Les trois dernières connexions chez ce client |

## Lire les couleurs

- **Rouge** : une erreur constatée. Serveur qui ne répond pas, sauvegarde en échec, dépôt ou nœud hors ligne. La carte est alors encadrée de rouge.
- **Orange** : un avertissement, une lecture impossible ou un relevé de plus de 24 heures.
- **Gris** : une donnée absente. « Jamais lu » ou « État en direct non activé » ne veulent pas dire que tout va bien.
- **Une machine éteinte** est listée sans être comptée comme une erreur : elle l'est peut-être exprès.

Quand la dernière lecture échoue, Hublot garde la précédente avec son âge et affiche la raison de l'échec.

## Rafraîchir

Clique sur le nom de l'hyperviseur ou du serveur Veeam, puis connecte-toi. Tant que son onglet est ouvert, ses chiffres se mettent à jour. Ils sont gardés dans `releves.json`, sans mot de passe.

## Ce qu'est un client

**Un client =** choisit le niveau de dossier : principal, sous-dossier ou automatique. En automatique, un dossier unique comme « Clients » qui contient tout le reste est sauté.
