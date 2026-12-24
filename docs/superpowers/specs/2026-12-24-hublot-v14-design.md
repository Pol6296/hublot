# Hublot 0.14.0

## Demandé

1. Intégration Veeam.
2. NAS Synology et QNAP, identifiant et mot de passe sur deux pages.
3. Clic droit dans le vide de la barre de gauche : ajouter une fiche ou un dossier.
4. Onglet « Outils » à côté de « Connexions ».
5. Scanner : plusieurs plages, ports les plus utilisés ou tous.
6. Le bouton clair / sombre revient au thème choisi.

## Choix

- **Schéma 14** : `light_theme`, `dark_theme`, `FolderMeta.kept` (dossier créé vide), types `Veeam`, `Synology`, `Qnap`. Le format du coffre ne change pas.
- **Veeam** : API REST officielle, port 9419. Version de l'API cherchée du plus ancien au plus récent ; un refus d'identifiants n'est jamais réessayé. Écritures limitées à démarrer, relancer, arrêter, avec confirmation.
- **NAS** : aucune documentation publique ne décrit les pages de connexion. Les champs sont reconnus à leur rôle, pas à leur nom. Un seul envoi du mot de passe par onglet, retenu dans `sessionStorage` sans aucun secret.
- **Scan long** (plus de 1025 ports) : découverte d'abord, puis 4 équipements à la fois et 256 connexions au plus.
- **Volet Outils** : ajouté une fois aux dispositions existantes ; fermé, il le reste.

## Non validé en réel

Veeam, DSM et QTS : seulement des serveurs et des pages simulés.
