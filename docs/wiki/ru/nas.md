# NAS Synology et QNAP

Une fiche **Synology** ou **QNAP** ouvre l'interface du NAS dans un onglet et s'y connecte seule.

> Cette partie a été essayée sur des pages de connexion simulées, pas encore sur un vrai NAS. Voir [ce qui a été essayé](fiabilite.md).

## Créer la fiche

1. **+ Nouvelle › Synology** ou **QNAP**.
2. Hôte : l'adresse du NAS. Sans port, Hublot utilise `https` et le port 5001 pour Synology, 443 pour QNAP. Sinon, écris l'adresse entière, comme `http://nas.lan:5000` ou `http://nas.lan:8080`.
3. Utilisateur et mot de passe : dans le coffre ou liés à Bitwarden.

## La connexion en deux pages

Le NAS demande l'identifiant, puis le mot de passe sur la page suivante. Hublot remplit l'identifiant, passe à la suite, attend le champ du mot de passe, le remplit et valide.

- Le mot de passe n'est envoyé qu'**une fois par onglet**. Un NAS bloque ton adresse après plusieurs refus.
- S'il est refusé, ou après une déconnexion, corrige la fiche puis clique sur **Remplir**.
- Un code de double authentification reste à taper toi-même.
- Rien n'est rempli si la page n'est pas à l'adresse de la fiche.

## Votre connexion n'est pas privée

Un NAS a souvent un certificat auto-signé. Voir [Pages web](web.md) pour ne plus afficher cet avertissement.
