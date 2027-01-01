# Audit de l'interface (phase 6)

Audit fait le 22/12/2026 sur la branche `feat/phase6-audit-ui`, après les phases 1 à 5 (thèmes, sessions intégrées, navigateur, Bitwarden).

## Méthode

Chaque écran est capturé par Hublot lui-même (`--screenshot`), en mode démo, à plusieurs tailles et échelles :

| Cas | Options | Surface utile |
|---|---|---|
| Taille minimale de la fenêtre | `--size 760x440` | 760 × 440 points |
| Écran 1366 × 768 à 125 % | `--size 1366x768 --scale 1.25` | 1093 × 614 points |
| Écran Full HD à 150 % | `--size 1920x1080 --scale 1.5` | 1280 × 720 points |
| Écran Full HD à 200 % | `--size 1920x1080 --scale 2` | 960 × 540 points |

`--scale` reproduit la mise à l'échelle de Windows par le facteur de zoom d'egui : la mise en page est celle d'un vrai écran à cette échelle, et le rendu du texte se fait à la résolution physique.

Écrans parcourus, en thème sombre et clair :
- **Fenêtre principale** : barre du haut, arbre, favoris, onglets, barre d'état.
- **Onglets** : fiche, éditeur (et ses sous-onglets RDP), Réglages, multi-ping, scanner, aperçu d'import.
- **Palette** Ctrl+K.
- **Fenêtres** : Icône et couleur d'un dossier, coffre, Bitwarden, suppression, renommage de dossier.
  - Nouvelle option de capture `--dialog coffre|bitwarden|supprimer|renommer`, active en démo seulement.

Le contraste est mesuré par un test automatique sur les 11 thèmes (`theme::tests::contrastes_de_tous_les_themes`), selon WCAG 2.1 :
- texte principal : 7 (AAA) ;
- texte secondaire et texte des boutons : 4,5 (AA) ;
- accents et couleurs d'état : 3.

## Problèmes et corrections

### Espacements et alignements

| # | Problème | Correction |
|---|---|---|
| 1 | Espacements pris au cas par cas : 2, 5, 6, 9, 10, 14, 18, 22, 28, 40 points. | Échelle unique 4 / 8 / 12 / 16 / 24 / 32 (`theme::SPACE_S` à `SPACE_XXL`). Tous les `add_space`, marges de cadres et espacements de grilles y sont ramenés. Seuls restent les marges des pastilles (8 × 2), l'écart de 1 point entre les lignes de l'arbre et deux recalages de ligne de base de 2 points. |
| 2 | Espacement vertical global de 6 points, hors échelle. | 4 points (`SPACE_S`). Les grilles de formulaire passent à 16 × 8. |
| 3 | Éditeur : champs de largeurs disparates (200, 260 et 320 points). Les bords droits ne s'alignaient pas. | Champs simples à 320 points. Les champs suivis d'un complément (Port, Choisir, cadenas du mot de passe) restent à 260 points. |
| 4 | Éditeur : « Robustesse » centré verticalement sur toute la hauteur des conseils, loin de la jauge. | Libellé aligné en haut, au niveau de la jauge. |
| 5 | Fenêtres de dialogue hétérogènes : titres en 17 ou 20 points, explications en petit ou en taille normale, bouton principal tantôt mis en avant, tantôt non. Le coffre était une fenêtre flottante avec une croix, les autres des modales. | Toutes en modale : titre en style « heading », explication en gris taille normale, bouton principal plein (Valider, Renommer, Déverrouiller). Le bouton Supprimer reste rouge. Les boutons font 32 points de haut. |

### Textes tronqués et débordements

| # | Problème | Correction |
|---|---|---|
| 6 | Barre d'état à 760 points : « Mode démo » et « Pas de coffre » passaient sous les mesures CPU et RAM (texte superposé). | Les mesures sont placées d'abord à droite. Les infos de gauche prennent la place restante et sont coupées net au besoin. Sous 980 points : réseau masqué, RAM en pourcentage, « libres » retiré. |
| 7 | Barre du haut à 200 % : le champ de recherche passait sous « Nouvelle », et « Ctrl K » chevauchait le bouton. | Le champ rétrécit jusqu'à 120 points. « Ctrl K » est masqué sous 300 points, et le texte devient « Rechercher… » sous 240 points. Le texte est découpé dans le champ. |
| 8 | Arbre : un nom de dossier long (« Armateur du Nord ») recouvrait le compteur. Un nom de fiche long sortait du volet. | Noms sur une ligne, coupés par « … » avant le compteur, ou avant l'étoile et la pastille d'état. |
| 9 | Filtre de l'arbre : « Filtrer (Ctrl+F) » tronqué en « Filtrer (C… » dans un volet étroit. | Indication réduite à « Filtrer ». Le raccourci Ctrl+F est ajouté à la liste des raccourcis de l'accueil. |
| 10 | Palette Ctrl+K à faible hauteur : le champ de recherche sortait par le haut de la fenêtre. | Largeur limitée à la fenêtre, liste dans une zone qui défile, élément choisi au clavier toujours visible. |
| 11 | Aperçu d'import : la 4ᵉ carte de chiffres était coupée à droite. Les cartes, dessinées dans des cadres, ne passaient pas à la ligne. | Cartes de taille connue d'avance : la rangée passe à la ligne. |
| 12 | Scanner : la colonne Ports, Préréglages et Délai était coupée à droite sous 1000 points environ. | Sous 716 points de large, les ports passent sous les plages. Le champ s'adapte à la largeur, et les lignes de préréglages et de délai passent à la ligne. |

### Contraste

| # | Problème | Mesure | Correction |
|---|---|---|---|
| 13 | Titres des onglets (« Favoris », « Connexions », nom de la fiche) gris clair dans tous les thèmes : sans couleur explicite, egui garde son gris par défaut #A0A0A0. | 2,3 sur fond clair | Couleur du texte du thème. |
| 14 | Sombre et OLED : texte blanc sur les boutons rouille. | 3,53 | Fond des boutons principaux `#BA532C` (4,55), survol `#A84A27`. L'accent rouille des liens et icônes ne change pas. Nouveau champ `Palette::button`. |
| 15 | Sombre : texte secondaire sur les surfaces surélevées. | 4,42 | `#8A9CAD` (4,70). |
| 16 | Clair : texte secondaire sur le volet latéral. | 4,48 | `#586877` (4,69). |

Les 8 autres thèmes passaient déjà tous les seuils. Le test protège désormais les 11 thèmes contre toute régression.

### Mise à l'échelle et taille minimale

- **Rendu à 125, 150 et 200 %** : net, sans flou. egui rend le texte et les icônes à la résolution physique.
- **Mise en page** : correcte dans les quatre cas du tableau de méthode après les corrections 6 à 12.
- **Taille minimale** : 760 × 440 points, inchangée. Tous les écrans y restent utilisables : rien ne se superpose, et le contenu trop long défile ou passe à la ligne.

### Séparations

Aucune séparation en double trouvée. Les sections des Réglages sont séparées par l'espacement de 16 points et leurs titres en gras, comme le reste de l'application. Les barres du haut et d'état ont chacune un seul trait de bordure.

## Non vérifié ici

- **Scintillement au redimensionnement** : mes outils ne capturent que des images fixes produites par Hublot, pas un redimensionnement en direct. Je ne l'ai donc pas observé.
  - Côté code, les fenêtres Windows intégrées (bureau RDP, page web) sont repositionnées à chaque image, et masquées quand leur onglet n'est pas affiché.
  - **À tester à la main** : ouvre une session RDP et un onglet web côte à côte. Redimensionne la fenêtre et un séparateur de zones : il ne doit rester ni bande vide ni ancienne image.
- **Vrai écran à 125, 150 et 200 %** : la mise à l'échelle est simulée par le zoom d'egui.
  - **À tester à la main** : Paramètres Windows › Affichage › Échelle, puis relancer Hublot.
  - Sur un vrai écran, la taille minimale de 760 × 440 points vaut 1520 × 880 pixels à 200 %. Elle tient sur un écran Full HD.

# Deuxième passe (23/12/2026, version 0.13.0)

## Méthode

Un test automatique, `layout_audit::aucun_chevauchement`, dessine chaque écran du mode démo sans ouvrir de fenêtre, puis cherche :
- un texte coupé par le bord de sa zone ;
- deux textes superposés ;
- deux boutons qui se chevauchent ;
- une fenêtre qui sort de l'écran.

Il parcourt 74 écrans (pages, boîtes de dialogue, menus ouverts, sous-onglets, vingt onglets ouverts), en 5 tailles de fenêtre, avec des noms courts puis très longs. Il tourne avec les autres tests : un défaut de ce type bloque désormais la vérification GitHub.

## Problèmes et corrections

| # | Problème | Correction |
|---|---|---|
| 17 | Textes à chasse fixe (adresses, hôtes, IP) posés 4 points trop haut par rapport au reste de la ligne, partout. | Police décalée vers le bas, et Consolas sur tous les PC (Cascadia, plus large, coupait aussi une colonne du multi-ping). Test `chasse_fixe_alignee`. |
| 18 | Barre d'onglets pleine : l'onglet qui vient de s'ouvrir restait hors de l'écran. | La barre défile jusqu'à lui. Test `onglet_ouvert_visible`. |
| 19 | Éditeur à 760 points : les types « vCenter » et « PowerShell » sortaient de la fenêtre et ne pouvaient pas être choisis. Même défaut sur « Navigateur » et la note du fichier .rdp signé. | Les choix passent à la ligne. |
| 20 | Options RDP à 760 points : libellés longs et cases à cocher coupés à droite. | Le libellé et la case passent à la ligne. |
| 21 | Éditeur : trait vertical isolé après « Avancé ». | Retiré. |
| 22 | Fiche avec un nom, une adresse ou des tags longs : texte coupé à droite. | Nom réduit par « … », adresse et valeurs à la ligne. |
| 23 | Palette Ctrl+K : un nom long passait sous « Entrée connecter, Ctrl+Entrée fiche ». | Nom et adresse réduits par « … » avant l'indication. |
| 24 | Commande groupée : avec des noms longs, la fenêtre devenait plus large que l'écran. | Nom et compte réduits par « … ». |
| 25 | Groupe de lancement : un nom ou un dossier long recouvrait le numéro d'ordre. | Place gardée pour le numéro. |
| 26 | Proxmox et vCenter dans un volet étroit : le compteur passait sous le filtre. | Filtre et boutons sur une deuxième ligne. |
| 27 | Journal des connexions dans un volet étroit : dates et durées tronquées. | Colonnes élargies ; l'utilisateur Windows passe dans l'infobulle. |
| 28 | Multi-ping : « surveillance arrêté ». | « arrêtée ». |
| 29 | Un outil ouvert depuis une page (carte « Multi-ping » ou « Scanner réseau ») s'ouvrait derrière elle. | Il passe devant. Test `volet_outils_ajoute_une_seule_fois`. |
| 30 | Veeam dans un volet étroit : dates et résultats coupés. | Quatre colonnes au lieu de sept. |

## Parcours joués dans l'application (0.15.0)

| # | Problème | Correction |
|---|---|---|
| 31 | Curseur : croix fléchée au survol des onglets et des lignes, curseur « texte » sur chaque libellé, dernier curseur de Hublot remis sans cesse sur les bureaux RDP et les pages web. | Curseurs réservés au déplacement et aux textes à copier ; la session garde le sien. Tests `pas_de_croix_au_survol` et `curseur_laisse_au_bureau_distant`. |
| 32 | Palette : après une recherche sans résultat, la liste restait haute d'une ligne. Même défaut possible dans six autres fenêtres. | Hauteur rendue. Test `filtres_dans_l_arbre_et_la_palette`. |
| 33 | Un onglet d'édition se fermait sans prévenir en perdant la saisie. | Question avant de fermer. Test `editeur_modifie_ferme_apres_confirmation`. |
| 34 | Terminal : touches perdues après une connexion ou un changement d'onglet, jusqu'à un clic. | Clavier rendu au terminal. Test `clavier_rendu_au_terminal_sans_clic`. |
| 35 | Entrée ne validait pas les mots de passe SSH, VNC, tunnel et Bitwarden, ni la création du coffre. | Corrigé. Test `entree_valide_le_mot_de_passe` (SSH). |
| 36 | « ✓ Renommée » affiché alors que l'enregistrement avait échoué. | Seul l'échec s'affiche. Test `pas_de_reussite_annoncee_apres_un_echec`. |
| 37 | « 1 résultat(s) », « 1 connexions ». | Accord au nombre, partout. Test `singulier_et_pluriel`. |

## Arbre et logos (0.16.0)

| # | Problème | Correction |
|---|---|---|
| 38 | « Icône et couleur » d'un dossier : avec les logos en plus, la fenêtre dépassait un écran de 440 points de haut. | Le choix défile, les boutons restent visibles. |
| 39 | Logos : une couleur de marque très sombre ou très claire se perdait dans certains thèmes. | Couleur rapprochée du texte jusqu'à un contraste de 3, vérifié sur tous les thèmes. |

## Mise à jour intégrée (0.17.0)

| # | Problème | Correction |
|---|---|---|
| 40 | « Vérifier les mises à jour » ajouté au menu principal : il dépassait un écran de 440 points de haut. | Action retirée du menu, placée dans la palette et la barre du bas. |
| 41 | Barre de progression sans fond visible en thème clair. | Fond de la couleur des bordures. |
| 42 | Fenêtre étroite : l'annonce d'une mise à jour poussait l'état du coffre hors de la barre du bas. | Annonce plus courte, et nombre de connexions masqué tant qu'elle est là. Le test des écrans utilise maintenant une barre toujours pleine. |

## Colonne de gauche, noms accessibles (0.18.0)

| # | Problème | Correction |
|---|---|---|
| 43 | Rien ne montrait qu'une fiche était déjà ouverte dans un onglet. | Petite fenêtre vide (ouverte) ou pleine avec une barre à gauche (affichée), et le nombre d'onglets. La forme change, pas seulement la couleur. |
| 44 | Premier dessin du repère : il ressemblait à un dossier. | Redessiné en fenêtre avec sa barre de titre. |
| 45 | Confort, colonne étroite : « Groupe · 5 connexions » coupé net au bord. | Seconde ligne raccourcie par « … », comme la première. |
| 46 | Six boutons à icône seule n'avaient pas de nom pour un lecteur d'écran. | Nom ajouté. Le nouveau test `boutons_nommes` parcourt les écrans et refuse un bouton, une case ou un lien sans nom. |
| 47 | Fiche OpenVPN : « Ping et ports », « Scanner » et « Copier le mot de passe » portaient sur un nom de profil. | Actions retirées pour ce type. |
| 48 | Aucun contour sur la ligne de l'arbre qui a le clavier. | Contour visible dans les trois présentations. |

## Huit langues, profils réseau (0.18.2)

Le test des écrans tourne maintenant dans les huit langues, aux tailles 760 × 440 et 1180 × 2400. `HUBLOT_TEST_LANG` et `HUBLOT_TEST_SCALE` le limitent à une langue ou simulent Windows à 125, 150 et 200 %. Un second test refuse un texte resté en français dans une autre langue.

| # | Problème | Correction |
|---|---|---|
| 49 | Menus des Réglages et des Outils trop étroits pour l'allemand, l'espagnol et le russe. | Largeur du libellé le plus long, jusqu'à 240 points, puis « … » avec le nom entier au survol. |
| 50 | Barre du bas : « Mode démo » coupé en russe et en japonais. | Placé juste après la version. Les annonces longues sont raccourcies par « … ». |
| 51 | Volet « Outils » étroit : un titre long poussait toutes les lignes hors du volet. | Titre raccourci par « … ». |
| 52 | Aperçu d'import étroit : les trois choix de doublons sortaient à droite en russe. | Choix l'un sous l'autre sous 640 points. |
| 53 | Le test cliquait parfois sur un texte caché par le défilement. | Seuls les textes visibles sont cliqués. |
| 54 | Outils réseau à 125 % et plus : la phrase des deux grandes cartes sortait du cadre en espagnol, portugais et russe. | Phrase raccourcie par « … », entière au survol. |
| 55 | Benchmark en russe : un nom d'épreuve long poussait les résultats hors de la carte. | Nom raccourci par « … ». |
| 56 | « Ports » et les durées du bilan de démonstration restaient en français. | Traduits. |

Les 296 captures du wiki, 37 par langue, ont servi à relire les écrans dans chaque langue.

## Neuf ajouts (0.19.0)

Les écrans nouveaux sont dans le même test : modification groupée, reprise des sessions, ménage des copies, Windows Hello, Telnet, port série, Hyper-V, santé d'un serveur, import KeePass, traceroute et notes de version.

| # | Problème | Correction |
|---|---|---|
| 57 | Menu « Nouvelle » trop long pour une fenêtre basse, avec 16 types. | Il défile. |
| 58 | Barre d'une session série : les boutons sortaient à droite à 760 points. | Les commandes enregistrées laissent la place aux boutons fixes. |
| 59 | Traceroute : l'adresse d'un saut sans nom était plus haute que le reste de sa ligne. | Centrée comme les autres cellules. |
| 60 | Clic droit dans le vide : « Annuler la modification » restait proposé quand l'annulation ne pouvait plus réussir. | Proposé seulement tant qu'elle est possible. |
| 61 | Menu ≡ trop long pour une fenêtre basse, avec les notes de version. | Il défile. |

## Un seul menu des outils (0.19.1)

| # | Problème | Correction |
|---|---|---|
| 62 | Outils réseau : la page répétait le menu du volet de gauche. | Le menu de la page disparaît quand le volet « Outils » est devant, et revient sinon. |
| 63 | Outils réseau sur un grand écran : contenu collé à gauche, cartes et blocs de largeurs différentes. | Colonne centrée, bords alignés, à toutes les largeurs. |

## Lecture, rapports et alertes (0.20.0)

| # | Problème | Correction |
|---|---|---|
| 64 | Réglages, Tableau de bord, Santé et Import collés à gauche sur un grand écran. | Colonne centrée, comme les Outils réseau. |
| 65 | Ctrl et + agrandissait l'interface, mais la taille était perdue à la fermeture. | Gardée, et réglable dans Réglages › Apparence. |
| 66 | Un bouton grisé en bout de ligne pliait son texte sur trois lignes. | Il passe entier à la ligne suivante. |

## Non vérifié ici

Le test ne voit pas l'intérieur d'une vraie session (bureau RDP, page web, console), ni le scintillement pendant un redimensionnement.
