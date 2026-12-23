# VNC et PowerShell

## VNC

L'écran distant s'affiche dans un onglet, avec la souris, le clavier et le presse-papiers.

- Protocole RFB 3.3 à 3.8, encodages Raw, CopyRect et Zlib.
- Authentification : aucune, ou mot de passe VNC. Les serveurs qui imposent une autre méthode sont refusés avec un message.
- Port par défaut : 5900.

> VNC ne chiffre pas la session. Garde-le pour le réseau local ou un VPN.

## PowerShell à distance

L'onglet ouvre une session `Enter-PSSession` vers l'hôte, dans un terminal.

- L'hôte doit accepter la gestion à distance (WinRM). Sur le serveur, `Enable-PSRemoting` l'active.
- Hors domaine, Windows peut exiger que l'hôte figure dans `TrustedHosts` sur ton PC.
- PowerShell demande lui-même le mot de passe : Hublot lui donne seulement l'utilisateur.

## Ouverture externe

**Réglages › Connexions › Commandes d'ouverture externe** accepte un programme et ses arguments, avec `{host}`, `{port}` et `{user}`. Il est lancé sans shell. Un champ vide garde l'ouverture habituelle.
