# Diagnostic d'une connexion

Quand une fiche ne se connecte pas, **Diagnostiquer** cherche où ça bloque. Le bouton est sur la fiche, au clic droit dans l'arbre, et au-dessus d'une session en échec (**Chercher la cause**).

![Le diagnostic d'une fiche](img/diagnostic.png)

| Étape | Ce qui est vérifié |
|---|---|
| Nom (DNS) | Le nom donne une adresse |
| Réseau | La machine répond au ping |
| Port | Le port accepte une connexion, la refuse ou ne répond pas |
| Service | RDP, SSH et VNC : c'est bien le bon service qui répond |
| Certificat | Pages web et hyperviseurs : reconnu par Windows, accepté, ou changé |
| Clé du serveur | SSH : connue, inconnue ou changée |
| Authentification | Un mot de passe est prêt, manquant, ou dans un coffre fermé |

Chaque étape dit ce qui a été **constaté**. Quand Hublot suppose une cause, il écrit « probablement » et propose quoi vérifier.

- **Arrêter** interrompt la recherche. Ce qui a déjà été constaté reste affiché.
- Pour une fiche [OpenVPN](openvpn.md), les étapes sont le client, le profil, puis l'état lu dans le journal.
- **Aucun mot de passe n'est envoyé.** Un essai de plus pourrait bloquer le compte. Un refus d'identifiants vient donc du dernier essai de connexion, pas du diagnostic.
- Derrière un rebond SSH ou une passerelle RDP, seul ce premier serveur est testé. La machine finale n'est pas visible d'ici.
- Un ping sans réponse ne prouve rien : beaucoup de pare-feu le bloquent.
- **Tracer la route** montre par quels routeurs passe la connexion, voir [Outils réseau](outils.md).
- **Copier le résultat** donne un texte sans mot de passe, avec les actions proposées, à coller dans un ticket. Il contient le nom et l'adresse du serveur.
