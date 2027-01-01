# Interface

## La fenêtre

- **En haut** : la recherche (Ctrl+K), **+ Nouvelle**, les outils réseau, le thème, le cadenas du coffre et le menu.
- **À gauche** : les favoris et les connexions récentes, puis l'arbre des connexions. L'onglet **Outils**, à côté, ouvre les [outils réseau](outils.md). Ctrl+B, ou le bouton à droite du nom Hublot, la masque et la rend.
- **Au centre** : les onglets, où s'ouvrent les fiches, les sessions et les outils.
- **En bas** : un avertissement si une [sauvegarde](sauvegardes.md) pose problème, la version et la recherche de [mise à jour](securite.md), le nombre de connexions, l'état du coffre, puis le processeur, la mémoire, le disque système et le débit réseau du PC.

## Chercher et lancer : la palette

Ctrl+K ouvre la palette. Tape quelques lettres dans l'ordre, sans te soucier des accents : `srvad` trouve `SRV-AD01`. La recherche porte sur le nom, l'adresse, le dossier, l'utilisateur et les étiquettes.

![La palette Ctrl+K](img/palette.png)

- **Entrée** connecte, **Ctrl+Entrée** ouvre la fiche.
- **Filtres**, dans la palette et dans l'arbre :

| Filtre | Trouve |
|---|---|
| `client:acme` | Les fiches d'un dossier |
| `type:ssh` | Un type : rdp, ssh, web, vnc, proxmox, vcenter, veeam… |
| `nom:srv` `hote:10.0` `compte:admin` `tag:prod` | Un champ précis |
| `etat:injoignable` | joignable, injoignable, inconnu, favori, maintenance, hors service, verrouillé |

`client:acme type:ssh pare` combine deux filtres et une recherche. Le même filtre écrit deux fois vaut « ou ». Entre guillemets si la valeur contient un espace : `client:"acme lyon"`. Les noms anglais marchent aussi : `name:`, `host:`, `account:`, `state:down`.
- Les actions y sont aussi : tape « scanner », « journal », « thème » ou « wiki ».
- Le menu ≡, en haut à droite, ouvre aussi ce wiki et, juste en dessous, les **Notes de version** : ce que chaque version a changé, depuis la première.

## Trois présentations de la colonne de gauche

**Réglages › Apparence › Colonne de gauche**. Le choix s'applique tout de suite et reste au prochain démarrage.

![Les trois présentations : Classique, Compact et Confort](img/colonnes.png)

| Présentation | Pour quoi |
|---|---|
| Classique | Une ligne par fiche. Les dossiers des clients ressortent, des traits relient leurs sous-dossiers. C'est le choix de départ |
| Compact | Le plus de fiches à l'écran : lignes serrées, nombre de fiches à côté du nom, dossiers sans icône |
| Confort | Deux lignes par fiche, avec le type et l'adresse, et un bouton pour se connecter sur la ligne choisie ou survolée |

Favoris, dossiers, recherche, clic droit et raccourcis sont les mêmes partout.

## Repérer ce qui est ouvert

| Repère | Sens |
|---|---|
| Petite fenêtre vide | La fiche est ouverte dans un onglet |
| Petite fenêtre pleine et barre à gauche | C'est l'onglet affiché en ce moment |
| Un nombre à côté | Le nombre d'onglets ouverts sur cette fiche |
| Fond coloré | La fiche sélectionnée |
| Contour | La ligne qui a le clavier |

Un dossier replié montre aussi si l'une de ses fiches est ouverte. Laisse la souris sur une ligne pour lire son nom complet, son dossier et son état.

> « Ouverte dans un onglet » ne veut pas dire « connectée » : l'onglet peut montrer la fiche, ou une session coupée. Le rond et la croix de l'[état en direct](clients.md) parlent du serveur, pas de tes onglets.

## L'arbre

- **Un clic** montre la fiche, **un double-clic** se connecte. **Ctrl+clic** ou un clic molette ouvre un onglet de plus.
- **Glisse une fiche, un dossier ou un groupe** : un trait montre où il se posera, au-dessus ou en dessous d'une ligne. Lâché au milieu d'un dossier, il va dedans. Lâchée sur un groupe de lancement, une fiche s'y ajoute. Près d'un bord, la liste défile.
- **Sans la souris** : Alt+↑ et Alt+↓, ou **Monter** et **Descendre** au clic droit. **Ranger son contenu par nom**, au clic droit sur un dossier rangé à la main, rétablit l'ordre automatique.
- **Plusieurs fiches à la fois** : clique la première, puis la dernière avec **Maj**. **Ctrl+Maj+clic** ajoute ou retire une seule fiche. Glisse-les ensemble, ou clic droit pour les ouvrir, les [modifier ensemble](fiches.md), les déplacer, les ajouter à un groupe ou les supprimer. Échap annule le choix.
- Le champ **Filtrer** ne garde que les fiches correspondantes. Les deux flèches déplient ou replient tout.
- **Clic droit sur une fiche** : se connecter, ouvrir en externe, modifier, renommer, dupliquer, favoris, copier l'hôte ou le mot de passe, [diagnostiquer](diagnostic.md), exporter en .rdp, ajouter à un groupe, déplacer, supprimer.
- **Clic droit sur un dossier** : nouvelle connexion, nouveau sous-dossier, nouveau groupe de lancement, réglages du dossier, renommer, icône et couleur, monter ou descendre, supprimer.
- **Clic droit dans le vide** : nouvelle connexion ou nouveau dossier, même quand le carnet est vide.
- **Annuler une suppression** : depuis la notification, avec Ctrl+Z, ou par un clic droit dans le vide. Fiches, groupes, réglages et mots de passe reviennent à leur place, jusqu'à la suppression suivante ou la fermeture de Hublot.

> **Supprimer le dossier et son contenu…** efface aussi ses sous-dossiers, ses fiches et leurs mots de passe enregistrés. Hublot montre d'abord la liste, et prévient si une fiche sert de rebond SSH ou si une session est ouverte. Ctrl+Z l'annule jusqu'à la suppression suivante ou la fermeture de Hublot ; ensuite, seule une [sauvegarde](sauvegardes.md) permet de revenir en arrière.

Tant qu'un filtre est actif, l'ordre ne se change pas : une partie des lignes est cachée.

![Supprimer un dossier : la liste de ce qui sera effacé](img/supprimer-dossier.png)

## Plusieurs sessions côte à côte

Glisse un onglet vers un bord de la zone centrale : une zone se crée. Les zones s'imbriquent, et leurs séparateurs se déplacent à la souris. Chaque zone garde son propre clavier.

Les volets de gauche se déplacent de la même façon. Fermer un volet le masque ; **menu › Disposition** le réaffiche. La disposition est enregistrée dans `layout.json` et retrouvée au démarrage. Une session revient sous forme de fiche : rien ne se connecte tout seul.

Fermer l'onglet d'une session connectée (RDP, SSH, VNC, PowerShell), ou Hublot avec des sessions ouvertes, demande une confirmation. Elle se coupe dans **Réglages › Connexions › Sessions**.

**Menu › Disposition › Réinitialiser la disposition** remet tout à sa place d'origine.

## Mode discret

L'œil barré, en haut à droite, couvre d'un bandeau les noms de clients et de serveurs, les adresses IP, les domaines et les contacts, pendant un partage d'écran par exemple. Un second clic les rend. Il est toujours coupé au démarrage de Hublot.

![Le mode discret](img/discret.png)

> Un bureau RDP ou VNC et une page web restent visibles, comme un nom qui n'est pas dans ton carnet. Un dossier au nom courant, comme « Clients » ou « Serveurs », n'est pas couvert. Vérifie l'écran avant de le partager.

## Température du processeur

Beaucoup de PC ne la donnent pas sans droits administrateur. Hublot affiche alors celle de la puce graphique, et le dit au survol.
