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

## Fichiers

Le bouton **Fichiers** ouvre un volet SFTP à côté du terminal.

- **Double-clic** : ouvre un dossier ou télécharge un fichier. Tu peux aussi taper un chemin.
- **Envoyer des fichiers…** : choisis-les sur ton PC. Hublot demande avant de remplacer.
- **Clic droit** : télécharger, renommer, copier le chemin, supprimer.
- La suppression est définitive, et un dossier doit être vide.

## Ouverture externe

**Réglages › Connexions › Terminal** choisit entre Windows Terminal, `ssh.exe` et PuTTY. Le mot de passe n'est jamais mis dans la ligne de commande : le programme le demande.
