# Bitwarden

Hublot peut prendre les identifiants dans ton coffre Bitwarden, avec le programme officiel `bw`.

## Mise en place

1. Installe la CLI Bitwarden (`bw.exe`).
2. Connecte ton compte une fois, dans un terminal : `bw login`.
3. Dans **Réglages › Mots de passe › Bitwarden**, indique `bw.exe` s'il n'est pas trouvé tout seul, puis **Déverrouiller…**.
4. Dans une fiche, choisis l'élément à lier.

## Ce que fournit l'élément lié

| Type de fiche | Effet |
|---|---|
| RDP, SSH, VNC | Utilisateur et mot de passe à la connexion, avant le coffre de Hublot |
| Proxmox, vCenter | Utilisateur et mot de passe de l'hyperviseur |
| Web, iLO, iDRAC | Remplissage, si l'adresse de la page correspond à une URI de l'élément |
| PowerShell | Utilisateur ; le mot de passe est copié 30 secondes |

## Sécurité

- Le mot de passe maître Bitwarden et la clé de session restent en mémoire. Ils ne sont jamais sur le disque ni dans une ligne de commande.
- Le verrouillage est automatique après le délai choisi. `0` le désactive.
- La fiche ne garde que l'identifiant de l'élément, jamais son contenu.
