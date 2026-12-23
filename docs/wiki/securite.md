# Fichiers et sécurité

## Les fichiers de Hublot

Tout est à côté de `hublot.exe`.

| Fichier | Contenu | Chiffré |
|---|---|---|
| `data.json` | Fiches, dossiers, groupes, réglages | Non |
| `vault.bin` | Mots de passe | Oui |
| `journal.jsonl` | Journal des connexions | Non |
| `hublot.log`, `hublot-ancien.log` | Journal technique | Non |
| `scans.json` | Scans réseau enregistrés | Non |
| `layout.json` | Disposition de la fenêtre | Non |
| `icons/` | Images importées | Non |
| `webview/` | Cookies et cache des pages web | Par Windows, en partie |
| `veille.json` | Réglages d'alimentation de Windows à remettre | Non |
| `avant-restauration/` | Copies faites avant une restauration | Coffre seulement |
| `data.json.vN.bak` | Copie faite avant une conversion de format | Non |

> Les noms de serveurs, les comptes et les commandes SSH sont donc lisibles par qui ouvre ce dossier. N'y écris pas de mot de passe, et protège le disque avec BitLocker.

## Ce que Hublot fait sur le réseau

Il contacte seulement les machines de tes fiches, celles que tu indiques aux outils réseau, le VPN d'un dossier et, si tu l'utilises, Bitwarden par `bw`. Il n'envoie aucune statistique et ne cherche pas de mise à jour tout seul.

L'[état en direct](clients.md) est coupé au départ. Une fois activé, il teste le port des fiches du dossier toutes les 30 secondes.

## Les vérifications

- **SSH** : empreinte montrée avant le mot de passe ; clé changée refusée.
- **Rebond SSH** : clé de chaque serveur vérifiée ; tunnel ouvert sur ce PC seulement, le temps de l'onglet ; jamais de connexion directe à la place.
- **Proxmox et vCenter** : certificat inconnu montré avant tout envoi ; certificat changé signalé.
- **Web** : identifiants remplis seulement à l'adresse de la fiche ; certificat inconnu signalé, sauf si tu l'as accepté dans la [fiche](web.md).
- **Programmes externes** : hôte, utilisateur et domaine sont contrôlés, puis passés sans shell. Une fiche importée ne peut pas glisser une commande.

## Changer de version

Une nouvelle version peut convertir le carnet. Elle garde l'ancien en `data.json.vN.bak`. Pour revenir en arrière, remets cette copie sous le nom `data.json` avec l'ancien `hublot.exe`. Une version trop ancienne refuse d'enregistrer un carnet plus récent, pour ne pas l'abîmer.
