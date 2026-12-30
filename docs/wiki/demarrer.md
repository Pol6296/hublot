# Premiers pas

Hublot range tes connexions distantes dans un arbre et les ouvre dans des onglets. C'est un seul fichier, `hublot.exe`, pour Windows 10 et 11 : rien à installer, pas de droits administrateur.

![Hublot : l'arbre à gauche, la fiche d'un serveur à droite, l'état du PC en bas](img/accueil.png)

## Première ouverture

1. Range `hublot.exe` dans un dossier où tu as le droit d'écrire. Hublot y crée ses fichiers.
2. Lance-le et choisis ta langue parmi les huit proposées. Une page présente ensuite le logiciel, puis un assistant propose de reprendre tes connexions de Remote Desktop Manager (voir [Venir de RDM](import.md)).
3. Crée ta première fiche avec **+ Nouvelle** ou Ctrl+N, donne-lui un nom et une adresse, puis **Enregistrer**.
4. Double-clique sur la fiche dans l'arbre : la session s'ouvre dans un onglet.

![La page d'accueil du premier démarrage](img/bienvenue.png)

## Les mots à connaître

| Mot | Ce que c'est |
|---|---|
| Fiche | Une connexion : un nom, une adresse, un type et ses réglages |
| Carnet | Toutes tes fiches, dans `data.json` |
| Coffre | Tes mots de passe chiffrés, dans `vault.bin` |
| Session | Une connexion ouverte, dans un onglet |
| Dossier | Le plus souvent un client. `Clients/Acme` crée deux niveaux |
| Compte partagé | Un utilisateur et un mot de passe communs à plusieurs fiches |

## Rester à jour

Hublot prévient en bas à gauche quand une nouvelle version est publiée, et l'installe si tu le demandes. Le détail est dans [Fichiers et sécurité](securite.md).

## Emporter Hublot ailleurs

Copie le dossier entier sur une clé USB ou un autre PC. Le coffre s'ouvre partout avec ton mot de passe maître. Le détail de chaque fichier est dans [Fichiers et sécurité](securite.md).

> Évite d'ouvrir le même dossier depuis deux PC en même temps : le dernier qui enregistre l'emporte.
