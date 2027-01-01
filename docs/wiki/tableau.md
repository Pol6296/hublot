# Tableau de bord

**Menu › Tableau de bord** montre une carte par client : ce que Hublot sait déjà, et depuis quand.

![Le tableau de bord](img/tableau.png)

> Ouvrir cette page n'envoie rien sur le réseau. Elle relit ce que Hublot a vu pour la dernière fois.

| Ligne | D'où vient l'information |
|---|---|
| Serveurs | L'[état en direct](clients.md), s'il est activé pour le dossier |
| Un hyperviseur | La dernière lecture de sa fiche [Proxmox](proxmox.md), [vCenter](vcenter.md) ou [Hyper-V](hyperv.md) |
| Une iLO ou une iDRAC | Le dernier relevé de [santé](web.md), demandé depuis sa fiche |
| Un serveur Veeam | La dernière lecture de sa fiche [Veeam](veeam.md) |
| Certificats | Ceux des pages web qui ont expiré ou vont expirer, voir [Pages web](web.md) |
| Dernières visites | Les trois dernières connexions chez ce client |

## Lire les couleurs

- **Rouge** : une erreur constatée. Serveur qui ne répond pas, sauvegarde en échec, dépôt ou nœud hors ligne, certificat expiré. La carte est alors encadrée de rouge.
- **Orange** : un avertissement, un certificat qui expire dans moins de 30 jours, une lecture impossible ou un relevé de plus de 24 heures.
- **Gris** : une donnée absente. « Jamais lu » ou « État en direct non activé » ne veulent pas dire que tout va bien.
- **Une machine éteinte** est listée sans être comptée comme une erreur : elle l'est peut-être exprès.

Quand la dernière lecture échoue, Hublot garde la précédente avec son âge et affiche la raison de l'échec.

## Rafraîchir

Clique sur le nom de l'hyperviseur, de la carte iLO ou iDRAC ou du serveur Veeam, puis connecte-toi. Tant que son onglet est ouvert, ses chiffres se mettent à jour, sauf pour une carte iLO ou iDRAC, relue seulement à ta demande. Ils sont gardés dans `releves.json`, sans mot de passe.

## Ce qu'est un client

**Un client =** choisit le niveau de dossier : principal, sous-dossier ou automatique. En automatique, un dossier unique comme « Clients » qui contient tout le reste est sauté.
