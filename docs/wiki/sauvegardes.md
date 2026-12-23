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

1. Ferme Hublot.
2. Garde une copie du dossier actuel.
3. Copie `data.json`, `vault.bin`, `journal.jsonl`, `scans.json` et `icons/` de la sauvegarde à côté de `hublot.exe`.
4. Relance Hublot. Le mot de passe maître est celui du jour de la sauvegarde.
