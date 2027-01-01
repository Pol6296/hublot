# Pages web, iLO et iDRAC

## Page web

La page s'ouvre dans un onglet, avec WebView2, le moteur d'Edge fourni par Windows. Les boutons permettent de revenir, recharger, remplir les identifiants ou ouvrir la page dans le navigateur.

Les cookies et le cache sont dans `webview/`, à côté de `hublot.exe`. Une session web reste donc ouverte d'une fois sur l'autre.

## Remplissage automatique

Hublot remplit la page avec l'élément [Bitwarden](bitwarden.md) lié, sinon avec le mot de passe de la fiche. Il le fait seulement si :

- la page est à l'adresse de la fiche : même protocole, même hôte, même port. Le passage de `http` à `https` sur le même hôte est accepté ;
- les champs sont vides ;
- c'est une page de connexion, avec un seul champ de mot de passe.

Hublot remplit, mais c'est toi qui valides, sauf pour un [NAS](nas.md), où il se connecte jusqu'au bout. Le bouton **Remplir** relance l'opération.

## Votre connexion n'est pas privée

Cet avertissement s'affiche quand Windows ne reconnaît pas le certificat du site. C'est courant sur les iLO, iDRAC, box et imprimantes, dont le certificat est auto-signé.

Pour ne plus le voir, ouvre la fiche avec **Modifier** et coche **Certificat › Ouvrir sans l'avertissement**. L'option est coupée au départ et se règle fiche par fiche.

- Hublot lit le certificat du site à chaque ouverture, puis accepte celui-là seulement. Un autre site avec un certificat invalide reste bloqué.
- La page a son propre profil dans `webview/cert-…` : il faut s'y connecter une première fois.
- Un navigateur externe garde son avertissement.

> L'identité du site n'est plus vérifiée : quelqu'un qui détourne le réseau pourrait recevoir le mot de passe rempli. Réserve l'option à un réseau de confiance ou à un VPN.

## Fin du certificat

Hublot t'avertit quand le certificat d'une page `https` expire dans moins de 30 jours, ou a expiré : une fois par jour au plus. La date figure aussi dans la fiche et dans le [tableau de bord](tableau.md).

- Il la lit quand la page s'ouvre dans un onglet, et une fois par jour pour les fiches qui répondent à l'[état en direct](clients.md).
- La liaison est coupée dès que le certificat est reçu : aucune page n'est demandée, aucun identifiant n'est envoyé.
- Une page ouverte derrière un serveur SSH n'est pas suivie.

## Derrière un autre serveur

Choisis un serveur SSH dans **Passer par** : la page s'ouvre comme depuis ce serveur, voir [SSH](ssh.md). Elle a son propre profil dans `webview/via-…` : il faut s'y connecter une première fois.

## iLO et iDRAC

Ces deux types ouvrent la page d'une carte de gestion HPE ou Dell. Les formulaires affichés tard ou dans un cadre sont attendus pendant 20 secondes.

## Santé du serveur

![La santé d'un serveur, lue par sa carte iLO](img/sante.png)

**Santé**, sur la fiche ou au clic droit, lit l'état du serveur dans la carte : disques, RAID, alimentations, ventilateurs, températures et mémoire, avec le modèle, le numéro de série et le micrologiciel. Les problèmes sont toujours en haut.

- Le relevé se fait **quand tu le demandes**, jamais seul. **Relever à nouveau** l'actualise. Le [tableau de bord](tableau.md) garde le dernier résultat.
- Hublot lit seulement : il ne change rien et ferme sa session sur la carte à la fin.
- « Non fourni » veut dire que la carte n'a rien répondu. Ce n'est pas une panne.
- La première fois, Hublot montre l'empreinte du certificat et n'envoie rien avant ton accord.
- Un mot de passe refusé n'est jamais renvoyé seul.
- Il faut l'interface **Redfish**, en HTTPS : iLO 4, 5 ou 6, iDRAC 8 ou 9. Une iLO 3 ou une ancienne iDRAC 7 ne l'a pas.

> Essayé seulement contre des cartes **simulées**, voir [Ce qui a été essayé](fiabilite.md).

## Choisir le navigateur

Dans la fiche, **Navigateur** propose Hublot, Par défaut de Windows, Chrome, Edge ou Firefox. Hors de Hublot, le remplissage est impossible : le mot de passe est copié 30 secondes pour que tu le colles.
