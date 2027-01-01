# SSH et fichiers (SFTP)

Hublot a son propre client SSH : terminal et transfert de fichiers passent par une seule connexion, sans programme externe.

## Première connexion à un serveur

Hublot affiche l'empreinte du serveur **avant** d'envoyer le mot de passe. Compare-la si tu peux, puis **Faire confiance et continuer**. Elle est enregistrée dans `%USERPROFILE%\.ssh\known_hosts`, le fichier d'OpenSSH.

Si la clé d'un serveur connu a changé, la connexion est refusée. Après une réinstallation, retire l'ancienne avec `ssh-keygen -R nom-du-serveur`.

## Ordre d'authentification

1. Le mot de passe de la fiche, du compte partagé ou de Bitwarden.
2. Tes clés `id_ed25519`, `id_ecdsa` et `id_rsa`, dans `%USERPROFILE%\.ssh`. Leur phrase secrète est demandée si besoin.
3. La saisie, trois essais au plus.

Les questions du serveur, comme un code à usage unique, s'affichent dans l'onglet.

## Terminal

- Sélectionne à la souris, puis Ctrl+C copie. Sans sélection, Ctrl+C interrompt le programme distant.
- La molette remonte l'historique. Dans `less` ou `vim`, elle envoie des flèches.
- Ctrl+Maj+K ouvre la palette de Hublot.
- `exit` ferme l'onglet, sauf si un transfert de fichier est en cours.
- Après une coupure réseau, Hublot se [reconnecte seul](rdp.md), cinq fois au plus. Le programme distant, lui, est perdu : utilise `tmux` ou `screen` pour le garder.

## Commandes enregistrées

Un bouton par commande s'affiche au-dessus du terminal. **Un clic l'exécute aussitôt.** Elles se règlent dans **Réglages › Connexions › Commandes SSH**, et valent pour tous les serveurs.

> N'écris pas de mot de passe dans une commande : le carnet n'est pas chiffré.

## Envoyer une commande à plusieurs serveurs

1. Ouvre les sessions SSH, puis clique sur l'icône des couches, au-dessus d'un terminal.
2. Tape la commande ou choisis-en une enregistrée, puis coche les serveurs.
3. **Continuer** montre la commande et la liste. **Exécuter** l'envoie, avec Entrée.

![La confirmation avant l'envoi groupé](img/groupee.png)

Chaque terminal doit attendre une commande : dans `vim` ou un menu, le texte y serait tapé. Une session coupée entre-temps ne reçoit rien.

## Passer par un autre serveur

Pour un serveur joignable seulement depuis un autre, le bastion :

1. Crée une fiche SSH pour le bastion et vérifie qu'elle s'ouvre.
2. Dans la fiche du serveur caché, choisis le bastion dans **Passer par**.

| Type | Ce que fait Hublot |
|---|---|
| SSH | Il ouvre la session à l'intérieur de celle du bastion |
| RDP | Il relie un port de ce PC au serveur, par le bastion |
| Page web | Toute la page passe par le bastion, qui trouve aussi les noms internes |

- L'adresse de la fiche est celle vue **depuis le bastion**.
- La clé de chaque serveur est vérifiée, et chaque question dit quel serveur la pose. Le bastion peut lui-même passer par un autre.
- Si le bastion est injoignable ou supprimé, la connexion échoue. Hublot n'essaie jamais en direct.
- En RDP, Windows avertit que l'identité du serveur n'est pas vérifiée : son certificat ne porte pas l'adresse du tunnel.
- La fiche s'ouvre toujours dans Hublot. VNC, PowerShell, Proxmox et vCenter ne passent pas par un rebond, ni une fiche RDP qui a sa propre passerelle ou qui exige `mstsc`.

> Tant que l'onglet est ouvert, les autres programmes de ce PC peuvent aussi utiliser le port local du tunnel, comme avec `ssh -L`. Il n'est pas visible du réseau.

## Fichiers

Le bouton **Fichiers** ouvre un volet SFTP à côté du terminal.

- **Double-clic** : ouvre un dossier ou télécharge un fichier. Tu peux aussi taper un chemin.
- **Envoyer des fichiers…** : choisis-les sur ton PC. Hublot demande avant de remplacer.
- **Glisser depuis l'Explorateur** : des fichiers lâchés sur le volet partent dans le dossier affiché. Lâchés sur le terminal, le volet s'ouvre et Hublot demande où les envoyer. Les dossiers ne s'envoient pas.
- **Clic droit** : télécharger, renommer, copier le chemin, supprimer.
- La suppression est définitive, et un dossier doit être vide.

## Ouverture externe

**Réglages › Connexions › Terminal** choisit entre Windows Terminal, `ssh.exe` et PuTTY. Le mot de passe n'est jamais mis dans la ligne de commande : le programme le demande.
