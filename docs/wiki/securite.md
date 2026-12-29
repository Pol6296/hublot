# Fichiers et sécurité

## Les fichiers de Hublot

Tout est à côté de `hublot.exe`.

| Fichier | Contenu | Chiffré |
|---|---|---|
| `data.json` | Fiches, dossiers, groupes, réglages | Au choix |
| `vault.bin` | Mots de passe | Oui |
| `journal.jsonl` | Journal des connexions | Au choix |
| `hublot.log`, `hublot-ancien.log` | Journal technique | Non |
| `scans.json` | Scans réseau enregistrés | Au choix |
| `releves.json` | Derniers états lus pour le [tableau de bord](tableau.md) | Au choix |
| `layout.json` | Disposition de la fenêtre | Au choix |
| `icons/` | Images importées | Non |
| `webview/` | Cookies et cache des pages web | Par Windows, en partie |
| `veille.json` | Réglages d'alimentation de Windows à remettre | Non |
| `avant-restauration/` | Copies faites avant une restauration ou un chiffrement | Coffre, et carnet s'il l'était |
| `data.json.vN.bak` | Copie faite avant une conversion de format | Non |

> Sans carnet chiffré, les noms de serveurs, les comptes et les commandes SSH sont lisibles par qui ouvre ce dossier. N'écris jamais de mot de passe dans une commande ou une note, et protège le disque avec BitLocker.

## Chiffrer le carnet

**Réglages › Mots de passe › Protection du carnet › Chiffrer le carnet…** Facultatif, et réversible.

![La confirmation avant de chiffrer](img/chiffrer.png)

- Les fichiers « Au choix » du tableau sont chiffrés avec XChaCha20-Poly1305, comme le coffre. Leur clé est tirée au hasard et rangée **dans le coffre**.
- Hublot demande le mot de passe maître à chaque démarrage. Rien ne s'affiche avant.
- Une copie vérifiée du carnet est faite juste avant, dans `avant-restauration/`. Elle est en clair : supprime-la depuis le même réglage une fois rassuré.

Les limites à connaître :

- **Mot de passe maître oublié, ou `vault.bin` perdu : le carnet est perdu aussi.** Garde une sauvegarde planifiée, elle contient les deux.
- Le journal technique, les profils des pages web et tes anciennes sauvegardes restent lisibles.
- Verrouiller le coffre ne masque pas un carnet déjà ouvert à l'écran.
- L'optimisation « carte graphique rapide » n'est pas appliquée : ce réglage se lit avant l'ouverture du carnet.
- Une version de Hublot plus ancienne que la 0.15 ne lit pas un carnet chiffré. **Remettre en clair…** d'abord.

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
