# Réglages

Ctrl+, ouvre les réglages, rangés en six catégories. Chaque changement est enregistré aussitôt.

## Apparence

Onze thèmes, appliqués immédiatement. **Comme Windows** suit le mode clair ou sombre de Windows.

![Les thèmes](img/themes.png)

## Connexions

- **Sessions** : fermer ou non l'onglet quand tu te déconnectes, voir [RDP](rdp.md).
- **Terminal** : programme utilisé pour ouvrir SSH hors de Hublot.
- **Commandes d'ouverture externe** : pour VNC, Web et PowerShell, voir [VNC et PowerShell](vnc.md).
- **Commandes SSH** : les boutons affichés au-dessus du [terminal](ssh.md).

## Mots de passe

Comptes partagés, [verrouillage du coffre](coffre.md), bilan, [Bitwarden](bitwarden.md) et récupération depuis [Remote Desktop Manager](import.md).

## Sauvegardes

Voir [Sauvegardes](sauvegardes.md).

## Système

- **Veille** : empêche le PC de se mettre en veille tant que Hublot est ouvert. L'écran peut toujours s'éteindre.
- **Fichiers** : l'emplacement du carnet, du coffre et du journal.

## Performances

Le **benchmark** lance six épreuves sur des données fictives. 1000 correspond au PC de référence : 2000 est deux fois plus rapide. Il mesure le processeur, pas l'affichage ni le réseau.

![Le benchmark](img/benchmark.png)

| Épreuve | Où tu le ressens |
|---|---|
| Recherche floue | Ctrl+K et le filtre de l'arbre |
| Écriture et relecture JSON | Démarrage et chaque modification |
| Arbre des dossiers | Quand l'arbre change |
| Génération de fichiers .rdp | Imperceptible pour une connexion |
| Coffre chiffré | Déverrouillage, lent exprès |
| Analyse d'un export RDM | Pendant une migration |

Cinq **optimisations** sont coupées au départ. Aucune ne modifie Windows.

| Optimisation | Ce qu'elle coûte |
|---|---|
| Passer Hublot devant les autres programmes | Les autres peuvent ralentir un peu |
| Garder la pleine vitesse en arrière-plan | Un peu plus de batterie |
| Utiliser la carte graphique la plus puissante | Batterie, chaleur et mémoire ; actif au prochain démarrage |
| Couper les animations | Ouvertures plus sèches à l'œil. Elles sont aussi coupées si Windows les coupe |
| Mesurer le PC moins souvent | Barre du bas mise à jour toutes les 10 secondes au lieu de 2 |
