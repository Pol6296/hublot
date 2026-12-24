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

## Derrière un autre serveur

Choisis un serveur SSH dans **Passer par** : la page s'ouvre comme depuis ce serveur, voir [SSH](ssh.md). Elle a son propre profil dans `webview/via-…` : il faut s'y connecter une première fois.

## iLO et iDRAC

Ces deux types ouvrent la page d'une carte de gestion HPE ou Dell. Les formulaires affichés tard ou dans un cadre sont attendus pendant 20 secondes.

## Choisir le navigateur

Dans la fiche, **Navigateur** propose Hublot, Par défaut de Windows, Chrome, Edge ou Firefox. Hors de Hublot, le remplissage est impossible : le mot de passe est copié 30 secondes pour que tu le colles.
