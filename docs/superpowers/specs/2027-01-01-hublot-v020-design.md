# Hublot 0.20.0 : six améliorations choisies par Pol

Lot : pages centrées, taille du texte, colonne de gauche masquable, rapport d'intervention, alerte certificats, notification en cas de panne.

Contraintes : aucune nouvelle bibliothèque, un seul exe, carnet au schéma 19 (les nouveaux réglages ont une valeur par défaut, donc le retour à la 0.19 reste possible), 8 langues, aucun vrai serveur contacté pendant les essais.

## 1. Pages centrées
Une seule fonction `centered(ui, largeur, contenu)` dans `settings_ui`, reprise de la page des outils. Utilisée par Outils réseau, Réglages, Tableau de bord, Santé et Import. Multi-ping, Scanner et Journal sont des tableaux : ils gardent toute la largeur.

## 2. Taille du texte
- `text_scale` : 80 à 150 %, 100 au départ. C'est l'agrandissement d'egui : tout grandit, sessions intégrées comprises dans leur placement. La taille minimale de la fenêtre suit.
- `terminal_size` : 9 à 24 points, 13 au départ.
- Ctrl + et Ctrl − marchaient déjà mais se perdaient à la fermeture : la valeur est maintenant gardée.
- Sans effet avec `--scale` (captures).

## 3. Colonne de gauche masquable
- Ctrl+B masque et réaffiche. Dans un terminal ou un bureau VNC, Ctrl+Maj+B, car Ctrl+B appartient au serveur (tmux).
- Un bureau RDP prend tout le clavier : un bouton dans la barre du haut fait la même chose.
- La disposition complète est gardée de côté et revient telle quelle, avec les onglets ouverts entre-temps. `layout.json` enregistre toujours la disposition complète : la colonne revient au démarrage.
- Ctrl+F, ou un volet demandé dans le menu, réaffiche la colonne.

## 4. Rapport d'intervention
- Journal des connexions : choix de la période (tout, ce mois-ci, mois dernier, 7 derniers jours), appliqué aussi à l'export CSV.
- Bouton « Rapport » : page HTML autonome, sans script externe, avec client, période, totaux par serveur, puis chaque connexion (début, durée, serveur, type, technicien). Son bouton « Imprimer ou enregistrer en PDF » disparaît à l'impression.
- Ni compte, ni adresse, ni mot de passe : le document part chez un client. Chaque texte est échappé.
- Une durée inconnue est écrite « inconnue » et n'entre pas dans le total.

## 5. Alerte certificats
- Date de fin lue par WinHTTP, sans rien envoyer à un site dont le certificat est refusé.
- Quand : à l'ouverture d'une page web dans Hublot ; et une fois par jour pour les fiches web des dossiers en « État en direct », déjà interrogés avec l'accord de l'utilisateur. Jamais à travers un rebond ou un VPN fermé.
- Résultat dans `releves.json`, champ à part pour que la 0.19 relise le fichier.
- Montré dans la fiche et dans le tableau de bord : rouge si expiré, orange à moins de 30 jours. Une annonce par certificat et par jour au plus.

## 6. Notification en cas de panne
- Multi-ping : case « Me prévenir quand un hôte tombe ou revient », cochée au départ.
- Tombé : trois échecs de suite après au moins une réponse. Revenu : première réponse ensuite. Un hôte jamais vu ne prévient pas.
- Notification Windows par l'icône de Hublot près de l'heure (`Shell_NotifyIcon`), présente seulement pendant la surveillance. Plusieurs hôtes dans le même instant : une seule notification.
- Un clic ramène la fenêtre au premier plan sur le multi-ping.

## Approches écartées
- Notification par WinRT : demande un raccourci installé avec un identifiant, contraire au portable.
- PDF fait par Hublot : écrire un PDF en russe, japonais et chinois demande d'y intégrer des polices. Le navigateur le fait déjà.
- Largeur de la colonne mise à zéro au lieu de la retirer : le séparateur resterait à l'écran.
