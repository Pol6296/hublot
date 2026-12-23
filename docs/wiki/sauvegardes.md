# Sauvegardes

**Réglages › Sauvegardes** copie tes données vers un ou plusieurs dossiers : autre disque, partage, OneDrive, Google Drive.

![Les réglages des sauvegardes](img/sauvegardes.png)

## Réglages d'une destination

- **Planification** : chaque jour à une heure fixe, ou à intervalle régulier.
- **Rétention** : le nombre de copies gardées. Les plus anciennes sont supprimées, et seulement celles créées par Hublot.
- **Sauvegarder maintenant** lance une copie tout de suite.
- La dernière réussite ou erreur est affichée. Un échec déclenche aussi une notification.

Les planifications sont contrôlées toutes les 30 secondes, tant que Hublot est ouvert. Une sauvegarde manquée est faite au démarrage suivant.

## Contenu

Chaque copie est un dossier `hublot-AAAAMMJJ-HHMMSS` avec le carnet, le coffre toujours chiffré, le journal, les scans enregistrés et les icônes importées. Elle est écrite sous un nom temporaire, vérifiée, puis renommée.

## Restaurer

**Réglages › Sauvegardes › Restaurer une sauvegarde…** remet le carnet et le coffre à une date passée.

![La liste des sauvegardes à restaurer](img/restaurer.png)

1. Ferme tes sessions, puis choisis une date dans la liste. **Choisir un dossier…** sert pour un autre disque, ou si le carnet est illisible.
2. Lis ce qui va changer, puis **Restaurer**.
3. Ouvre le coffre avec le mot de passe maître **du jour de la sauvegarde**.

- L'état actuel est d'abord copié dans `avant-restauration/`, à côté de `hublot.exe`. Il apparaît dans la même liste, pour revenir en arrière. Les cinq dernières copies sont gardées.
- Le journal des connexions et les destinations de sauvegarde restent ceux d'aujourd'hui.
- Une sauvegarde faite par une version plus récente de Hublot est refusée.

### À la main

Si Hublot ne démarre plus, ferme-le, garde une copie du dossier, puis copie `data.json`, `vault.bin`, `journal.jsonl`, `scans.json` et `icons/` de la sauvegarde à côté de `hublot.exe`.
