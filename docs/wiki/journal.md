# Journal des connexions

**Menu › Journal des connexions** montre qui s'est connecté, quand et combien de temps.

![Le journal des connexions](img/journal.png)

- Chaque ligne donne le début, la durée, la fiche, le dossier, le compte utilisé et l'utilisateur Windows.
- Filtre par dossier ou par texte. Le total des durées affichées est calculé.
- **Exporter (CSV)** enregistre les lignes affichées : pratique pour justifier une intervention.
- Un clic sur une ligne ouvre la fiche, si elle existe encore.

## À savoir

- Une session est notée quand elle est réellement connectée, pas quand elle échoue.
- Une connexion ouverte hors de Hublot est notée aussi, mais seule la durée de `mstsc` peut être suivie. Les autres indiquent « inconnue ».
- Le journal est dans `journal.jsonl`. Il ne contient aucun mot de passe, mais il n'est pas chiffré.
