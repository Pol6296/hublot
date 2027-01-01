# Clients et dossiers

Trois fonctions évitent de répéter les mêmes réglages pour chaque serveur d'un client.

## Comptes partagés

Un compte partagé contient un utilisateur, un domaine et un mot de passe. Toutes les fiches qui l'utilisent suivent : tu changes le mot de passe à un seul endroit.

- Crée-le dans **Réglages › Mots de passe › Comptes partagés**, ou depuis une fiche avec **Nouveau compte partagé…**.
- Le supprimer efface aussi son mot de passe. Ses fiches reprennent le leur, ou le redemandent.

## Regrouper les comptes répétés

**Réglages › Mots de passe › Regrouper les comptes répétés…** cherche, chez un même client, les fiches qui se connectent avec le même compte. Un client est un dossier de premier niveau.

![Les comptes répétés à regrouper](img/regrouper.png)

- Rien n'est coché d'avance : tu choisis chaque regroupement et le nom du compte.
- Une fiche sans mot de passe enregistré n'est pas comparée. Celles liées à Bitwarden ou importées d'un fichier .rdp sont laissées de côté.
- Chaque fiche garde son ancien utilisateur et son ancien mot de passe. Supprime le compte partagé pour revenir en arrière.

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

## VPN du client

Dans **Réglages du dossier…**, choisis le VPN du client. Hublot l'établit avant d'ouvrir une fiche du dossier, puis attend 45 secondes au plus. **Annuler** arrête tout.

| Choix | Ce qu'il faut renseigner |
|---|---|
| VPN de Windows | La connexion, choisie dans la liste. Connecte-la une fois depuis Windows en gardant le mot de passe |
| Autre programme | La commande de connexion et celle de déconnexion de Sophos, FortiClient, OpenVPN… |

- Hublot coupe le VPN 5 secondes après la fermeture du dernier onglet du client, **seulement s'il l'a ouvert lui-même**.
- Avec un autre programme, le VPN est considéré établi quand le serveur de la fiche répond. Derrière une passerelle RDP, c'est quand la commande se termine sans erreur.
- Si le serveur répond déjà avant le lancement, Hublot ne lance pas l'autre programme et te le dit. Vérifie alors que tu es sur le bon réseau : deux clients peuvent avoir les mêmes adresses.
- En RDP dans un onglet, Windows t'avertit s'il ne peut pas vérifier l'identité du serveur. Le niveau se change dans la fiche.
- Une commande qui contient un mot de passe du coffre est refusée : les autres programmes pourraient la lire.
- Un programme externe dont Hublot ne voit pas la fin, comme PuTTY, garde le VPN ouvert jusqu'à la fermeture du PC ou du VPN lui-même.

## État en direct

Coche **Montrer si les serveurs répondent** dans les réglages du dossier. Hublot teste alors le port de chaque fiche toutes les 30 secondes.

| Repère | Sens |
|---|---|
| Point plein | Le port répond |
| Croix | Le port ne répond pas |
| Anneau vide | Inconnu : pas encore testé, résultat trop ancien, ou serveur derrière une passerelle RDP ou un rebond SSH |

- Rien n'est testé quand la fenêtre est réduite. Au plus 16 tests partent ensemble.
- Chaque test ouvre puis referme une connexion : certains serveurs l'inscrivent dans leur journal.
- Un port qui répond ne prouve pas que le service fonctionne.

## Page client

Clic droit sur un dossier, **Page client…** : les contacts, le numéro de contrat et les consignes à lire avant d'intervenir. Tout s'enregistre pendant la saisie, avec le dossier. Ensuite, chaque fiche du dossier montre un lien vers cette page.

![La page d'un client](img/client.png)

> N'y écris aucun mot de passe : le carnet n'est pas le coffre.

## Inventaire

Clic droit sur un dossier, **Inventaire…** : la liste de ses connexions avec leur nom, leur type, leur adresse, leur dossier et leurs étiquettes, dans une page à imprimer ou à envoyer. Elle ne contient ni compte, ni mot de passe, ni note.

## Groupes de lancement

Un groupe ouvre plusieurs connexions d'un coup : les bureaux, la page web et le terminal d'une régie, par exemple.

1. Clic droit sur le dossier du client, **Nouveau groupe de lancement…**.
2. Coche les fiches. Elles s'ouvriront dans l'ordre où tu les coches.
3. Double-clique sur le groupe pour tout lancer. La palette le propose aussi.

![L'éditeur d'un groupe de lancement](img/groupe.png)

Le coffre n'est demandé qu'une fois. Supprimer un groupe garde ses fiches.
