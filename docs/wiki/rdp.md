# Bureau à distance (RDP)

## Dans Hublot ou dans mstsc

Par défaut, le bureau s'affiche dans un onglet. Hublot utilise le composant Bureau à distance de Windows, le même moteur que `mstsc`. La résolution suit la taille de l'onglet, une demi-seconde après le dernier changement.

Certains cas s'ouvrent toujours dans `mstsc`, parce que le composant ne les gère pas :

- fichier .rdp signé ;
- RemoteApp ;
- plusieurs écrans ;
- hôte Azure AD / Entra ID, Remote Credential Guard ou administration restreinte ;
- console d'une machine Hyper-V ;
- serveur KDC.

## Fin de session et reconnexion

| Ce qui arrive | Ce que fait Hublot |
|---|---|
| Tu te déconnectes ou fermes ta session Windows | L'onglet se ferme |
| Le réseau coupe | Cinq essais au plus, après 2, 5, 10, 20 puis 30 secondes. **Annuler** les arrête |
| Mot de passe refusé, session reprise ailleurs ou fermée par un administrateur | L'onglet reste, avec la cause et **Reconnecter** |
| Cause inconnue | L'onglet reste |

- Hublot ne réessaie **jamais** après un refus : ton compte pourrait être bloqué.
- La même règle vaut pour [SSH](ssh.md). Un onglet [VNC](vnc.md) reste toujours ouvert : ce protocole ne dit pas qui a coupé.
- Si le [VPN du client](clients.md) est tombé, Hublot le rétablit avec le premier essai, pour un VPN de Windows qu'il a ouvert.
- Pour garder l'onglet après une déconnexion, décoche **Réglages › Connexions › Fermer l'onglet quand je me déconnecte**.
- **Rétablir la connexion si elle est interrompue**, mise sur **Non** dans la page **Expérience** d'une fiche, coupe aussi les essais automatiques.

![Une session coupée, en attente du prochain essai](img/reconnexion.png)

## Serveur derrière un autre

Pour un bureau joignable seulement depuis un serveur SSH, choisis ce serveur dans **Passer par**, voir [SSH](ssh.md). Pour une passerelle Bureau à distance de Microsoft, utilise la page **RD Gateway**.

## Où va le mot de passe

- **Onglet Hublot** : transmis en mémoire au composant de Windows.
- **mstsc** : confié au Gestionnaire d'identification de Windows, cible `TERMSRV/hôte`, pour la session Windows en cours. Il est retiré à la fermeture de `mstsc`, au plus tard après 60 secondes. S'il y en avait déjà un, il est remis.

Le mot de passe n'est jamais dans un fichier .rdp ni dans une ligne de commande.

## Les pages d'options

| Page | Contenu |
|---|---|
| Général | Console (mode Admin), hôte Entra ID, machine Hyper-V |
| Affichage | Taille du bureau, plein écran, plusieurs écrans, zoom, couleurs, barre de connexion |
| Ressources locales | Son, micro, touches Windows, clavier, presse-papiers, imprimantes, disques, cartes à puce, caméras, USB |
| Programmes | RemoteApp, programme de démarrage, programme local lancé après la connexion |
| Expérience | Type de connexion, fond d'écran, polices, animations, cache, compression, reconnexion |
| Authentification | NLA, Entra ID, Remote Credential Guard, administration restreinte, KDC |
| RD Gateway | Serveur de passerelle, mode de connexion, exception pour les adresses locales |
| Avancé | Agitateur de souris, UDP, espace de travail, équilibrage de charge, broker |

**Par défaut** signifie que Hublot n'écrit pas l'option : Windows garde son comportement.

- **Hyper-V** : l'identifiant de la machine virtuelle passe la connexion sur le port 2179 de l'hôte.
- **Agitateur de souris** : quand `mstsc` est au premier plan, il bouge la souris d'un pixel aller-retour, toutes les 60 secondes par défaut. Il ne sert qu'aux sessions ouvertes dans `mstsc`.

## Fichiers .rdp

- **Importer** : menu, **Importer des connexions…**, puis choisis le fichier. Les clés inconnues, leur ordre et l'encodage sont gardés.
- **Exporter** : clic droit sur la fiche, **Exporter en .rdp…**. Seules les lignes que tu as changées sont réécrites.
- **Fichier signé** : tant qu'aucun champ signé ne change, Hublot utilise le fichier d'origine, à l'octet près. Si tu en modifies un, il te prévient avant d'enregistrer, car un broker RDS peut refuser un fichier sans signature.
