# Sauvegardes

**Réglages › Sauvegardes** copie tes données vers un ou plusieurs dossiers : autre disque, partage, OneDrive, Google Drive.

![Les réglages des sauvegardes](img/sauvegardes.png)

## Réglages d'une destination

- **Planification** : chaque jour à une heure fixe, ou à intervalle régulier.
- **Rétention** : le nombre de copies gardées. Les plus anciennes sont supprimées, et seulement celles créées par Hublot.
- **Sauvegarder maintenant** lance une copie tout de suite.
- La dernière réussite ou erreur est affichée. Un échec déclenche aussi une notification.

Les planifications sont contrôlées toutes les 30 secondes, tant que Hublot est ouvert. Une sauvegarde manquée est faite au démarrage suivant. Une sauvegarde en échec est retentée au bout de 30 minutes.

## Savoir si tes sauvegardes sont bonnes

La **barre du bas** avertit quand aucune sauvegarde n'est planifiée, ou que la dernière manque, échoue, date trop ou est abîmée. Un clic ouvre cette page.

Hublot relit la dernière copie de chaque destination après l'avoir faite, au démarrage, puis toutes les 12 heures : fichiers présents, contenu identique à l'original, carnet lisible, coffre reconnu. La ligne **Contrôle** donne le résultat. **Vérifier** relance ce contrôle.

Les **20 dernières tentatives** de chaque destination sont gardées, avec la raison de chaque échec.

| | Ce que ça prouve |
|---|---|
| Contrôle de la copie | Les fichiers sont là, intacts et lisibles |
| Essai de restauration | Le carnet se relit en entier et le coffre s'ouvre avec ton mot de passe maître |

Seul l'essai prouve que tu pourras revenir en arrière. Hublot affiche la date du dernier essai complet, et te propose de le refaire au bout de 90 jours.

> Les sauvegardes d'avant la 0.15 n'ont pas d'empreintes. Hublot vérifie qu'elles se lisent, sans pouvoir dire si un octet a changé.

## Contenu

Chaque copie est un dossier `hublot-AAAAMMJJ-HHMMSS` avec le carnet, le coffre toujours chiffré, le journal des connexions, les scans enregistrés, les icônes importées et l'empreinte SHA-256 de chaque fichier. Si le [carnet est chiffré](securite.md), sa copie l'est aussi. Elle est écrite sous un nom temporaire, vérifiée, puis renommée. La page des réglages rappelle ce qui est chiffré et ce qui ne l'est pas.

Ne sont pas copiés : le journal technique, la disposition des volets et les connexions gardées par les pages web.

## Anciennes copies du carnet

Hublot copie le carnet avant chaque changement de format, à côté de l'exe (`data.json.vN.bak`). Après une mise à jour, il propose une fois de supprimer les plus anciennes. **Réglages › Sauvegardes › Anciennes copies du carnet** le fait quand tu veux.

![La liste des copies à supprimer](img/copies.png)

Les **deux plus récentes** restent toujours, ainsi que celle qui permet de revenir à la version précédente. Rien n'est supprimé sans ton accord. Une copie d'un format plus récent que ton Hublot n'est jamais proposée.

## Restaurer

**Réglages › Sauvegardes › Restaurer une sauvegarde…** remet le carnet et le coffre à une date passée.

![La liste des sauvegardes à restaurer](img/restaurer.png)

1. Ferme tes sessions, puis choisis une date dans la liste. **Choisir un dossier…** sert pour un autre disque, ou si le carnet est illisible.
2. **Faire un essai** lit tout, sans rien remplacer. Avec le mot de passe maître de ce jour-là, il ouvre aussi le coffre de la sauvegarde. Sans lui, il le dit.
3. **Continuer**, lis ce qui va changer, puis **Restaurer**.
4. Ouvre le coffre avec le mot de passe maître **du jour de la sauvegarde**.

- L'état actuel est d'abord copié dans `avant-restauration/`, à côté de `hublot.exe`. Il apparaît dans la même liste, pour revenir en arrière. Les cinq dernières copies sont gardées.
- Une sauvegarde abîmée ou incomplète est marquée **inutilisable** et ne peut pas être choisie.
- Si l'écriture échoue en route, l'état d'avant est remis.
- Une sauvegarde faite avant de chiffrer le carnet le remet en clair. Hublot te prévient.
- Le journal des connexions et les destinations de sauvegarde restent ceux d'aujourd'hui.
- Une sauvegarde faite par une version plus récente de Hublot est refusée.

## À la main

Si Hublot ne démarre plus, ferme-le, garde une copie du dossier, puis copie `data.json`, `vault.bin`, `journal.jsonl`, `scans.json` et `icons/` de la sauvegarde à côté de `hublot.exe`.
