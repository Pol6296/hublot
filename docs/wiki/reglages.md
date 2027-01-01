# Réglages

Ctrl+, ouvre les réglages, rangés en six catégories. Chaque changement est enregistré aussitôt.

## Apparence

**Langue** : français, anglais, allemand, espagnol, portugais du Brésil, russe, japonais ou chinois simplifié. Le changement est immédiat, wiki compris. Tes fiches, tes notes et tes dossiers gardent les mots que tu as écrits. Sans choix de ta part, un carnet déjà utilisé reste en français.

Onze thèmes, appliqués immédiatement. **Comme Windows** suit le mode clair ou sombre de Windows. Le bouton soleil ou lune, en haut à droite, passe de ton dernier thème clair à ton dernier thème sombre.

![Les thèmes](img/themes.png)

**Taille du texte** : toute l'interface, de 80 à 150 %, et le terminal à part, de 9 à 24. Ctrl et +, Ctrl et - changent aussi la première. Hublot garde les deux d'un démarrage à l'autre.

**Colonne de gauche** : trois présentations, Classique, Compact et Confort, voir [Interface](interface.md).

## Connexions

- **Sessions** : fermer ou non l'onglet quand tu te déconnectes, voir [RDP](rdp.md), et demander avant de fermer une session connectée.
- **Au démarrage, rouvrir les sessions de la dernière fois** : demander, toujours ou jamais, voir ci-dessous.
- **Performances** : lire ou non les [performances d'un serveur](fiches.md) dès que sa fiche s'affiche.
- **OpenVPN** : le client utilisé par les fiches [OpenVPN](openvpn.md).
- **Terminal** : programme utilisé pour ouvrir SSH hors de Hublot.
- **Commandes d'ouverture externe** : pour VNC, Web et PowerShell, voir [VNC et PowerShell](vnc.md).
- **Commandes SSH** : les boutons affichés au-dessus du [terminal](ssh.md).

## Reprendre ses sessions

Hublot retient les sessions ouvertes quand tu le fermes. Au démarrage suivant, il propose de les rouvrir : coche celles que tu veux, puis **Rouvrir**. Le réglage permet aussi de les rouvrir sans demander, ou jamais.

![La proposition de rouvrir les sessions](img/reprise.png)

- Le coffre s'ouvre d'abord, si une session en a besoin.
- Les sessions s'ouvrent l'une après l'autre. Une qui échoue n'arrête pas les suivantes.
- Une fiche supprimée ou au statut « Verrouillé » n'est pas proposée.
- Après un plantage, la proposition est la même. Hublot ne retient ni mot de passe, ni contenu de session.

## Mots de passe

Comptes partagés, [verrouillage du coffre](coffre.md), [chiffrement du carnet](securite.md), [Windows Hello](coffre.md), bilan, [Bitwarden](bitwarden.md) et récupération depuis [Remote Desktop Manager](import.md).

## Sauvegardes

Voir [Sauvegardes](sauvegardes.md).

## Système

- **Veille** : empêche le PC de se mettre en veille tant que Hublot est ouvert, voir ci-dessous.
- **Fichiers** : l'emplacement du carnet, du coffre et des deux journaux.

## Empêcher la veille

Tant que Hublot est ouvert, sur secteur comme sur batterie :

- l'écran reste allumé, même après un verrouillage avec Windows+L ;
- fermer le capot, le bouton d'alimentation et le bouton de veille n'endorment plus le PC. Un bouton réglé sur « Arrêter » garde son rôle.

Hublot change pour cela le mode de gestion de l'alimentation de Windows. Les valeurs d'origine sont gardées dans `veille.json` et remises à la fermeture de Hublot ou à l'arrêt de Windows. Après un plantage, elles le sont au démarrage suivant de Hublot.

> Ferme Hublot avant de ranger le PC dans un sac : capot fermé, il continue de tourner et chauffe.

Windows garde la main dans trois cas : **Démarrer › Veille** choisi à la main, une batterie presque vide, et une règle imposée par ton entreprise.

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
