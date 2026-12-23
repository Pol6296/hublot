# Clients et dossiers

Trois fonctions évitent de répéter les mêmes réglages pour chaque serveur d'un client.

## Comptes partagés

Un compte partagé contient un utilisateur, un domaine et un mot de passe. Toutes les fiches qui l'utilisent suivent : tu changes le mot de passe à un seul endroit.

- Crée-le dans **Réglages › Mots de passe › Comptes partagés**, ou depuis une fiche avec **Nouveau compte partagé…**.
- Le supprimer efface aussi son mot de passe. Ses fiches redemanderont le leur.

## Réglages du dossier

Clic droit sur un dossier, **Réglages du dossier…**. Le compte, le domaine et les options RDP choisis valent pour ses fiches et ses sous-dossiers.

![Les réglages d'un dossier client](img/dossier.png)

Hublot complète une fiche dans cet ordre :

1. Ce que la fiche précise elle-même.
2. Le dossier le plus proche.
3. Les dossiers au-dessus, jusqu'à la racine.

- Le **compte** du dossier sert aux fiches RDP, SSH et PowerShell qui n'ont ni utilisateur ni mot de passe.
- Une **option RDP** suit le dossier tant qu'elle reste à sa valeur de départ dans la fiche.
- Décoche **Compléter avec les réglages du dossier** dans une fiche pour l'en exclure.

## Groupes de lancement

Un groupe ouvre plusieurs connexions d'un coup : les bureaux, la page web et le terminal d'une régie, par exemple.

1. Clic droit sur le dossier du client, **Nouveau groupe de lancement…**.
2. Coche les fiches. Elles s'ouvriront dans l'ordre où tu les coches.
3. Double-clique sur le groupe pour tout lancer. La palette le propose aussi.

![L'éditeur d'un groupe de lancement](img/groupe.png)

Le coffre n'est demandé qu'une fois. Supprimer un groupe garde ses fiches.
