# Hublot 0.11.0 : tu cliques, c'est ouvert

La demande validée le 23/12/2026 fait foi. Ce document note les choix faits en route.

| Sujet | Choix |
|---|---|
| Fin de session | `hublot_core::session_end` classe la cause : utilisateur, réseau, autre. Seule la première ferme l'onglet. |
| RDP | Le code vient de l'événement `OnDisconnected` et de `ExtendedDisconnectReason`. |
| SSH | Un code de sortie du terminal : utilisateur. Un canal perdu : réseau. Un signal : fermé par le serveur. |
| VNC | Le protocole ne dit pas qui ferme : cause inconnue, l'onglet reste. |
| PowerShell | Le programme se termine : l'onglet se ferme, sauf code d'erreur. |
| Reconnexion | 2, 5, 10, 20 puis 30 s, seulement si la session avait été ouverte. Les nouveaux essais internes du contrôle RDP sont coupés : un seul compteur. |
| Windows Hello | **Non livré.** Aucun code PIN ni capteur sur le PC de développement : impossible de prouver que la clé est protégée. Piste : clé RSA du fournisseur « Microsoft Passport Key Storage Provider », validation exigée à chaque usage. |
| Verrouillage | Délai réglable de 1 à 480 min ; état de verrouillage de Windows relu toutes les 2 s. |
| VPN | Windows : API RAS, identifiants enregistrés par Windows. Autres : commande de connexion et de déconnexion ; établi quand le port de la fiche répond. En RDP intégré derrière un VPN, le niveau d'authentification « Par défaut » devient « M'avertir » : une autre machine du réseau local peut porter la même adresse. |
| État en direct | Port TCP de la fiche, 16 tests à la fois, toutes les 30 s ; périmé après 90 s. |
| Scans | `scans.json`, à côté de `data.json`. |

Schéma 12 : trois réglages et deux champs de dossier (`vpn`, `live`). Aucune nouvelle crate.
