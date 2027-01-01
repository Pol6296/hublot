# Fichiers et sécurité

## Les fichiers de Hublot

Tout est à côté de `hublot.exe`.

| Fichier | Contenu | Chiffré |
|---|---|---|
| `data.json` | Fiches, dossiers, groupes, réglages | Au choix |
| `vault.bin` | Mots de passe | Oui |
| `hello.bin` | Clé du coffre, si [Windows Hello](coffre.md) est activé | Oui |
| `journal.jsonl` | Journal des connexions | Au choix |
| `hublot.log`, `hublot-ancien.log` | Journal technique | Non |
| `scans.json` | Scans réseau enregistrés | Au choix |
| `releves.json` | Derniers états lus pour le [tableau de bord](tableau.md) | Au choix |
| `layout.json` | Disposition de la fenêtre | Au choix |
| `langue.txt` | Langue choisie | Non |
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
- Hublot signale les copies encore en clair, à côté de l'exe et dans tes dossiers de sauvegarde. **Il ne supprime rien sans toi.**

Les limites à connaître :

- **Mot de passe maître oublié, ou `vault.bin` perdu : le carnet est perdu aussi.** Garde une sauvegarde planifiée, elle contient les deux.
- Le journal technique, les profils des pages web, tes anciennes sauvegardes et les fichiers que tu exportes (.rdp, CSV) restent lisibles.
- Supprimer une copie en clair est une suppression ordinaire : un outil de récupération peut encore en retrouver des morceaux sur le disque. BitLocker protège mieux.
- Verrouiller le coffre ne masque pas un carnet déjà ouvert à l'écran.
- L'optimisation « Utiliser la carte graphique la plus puissante » n'est pas appliquée : ce réglage se lit avant l'ouverture du carnet.
- Une version de Hublot plus ancienne que la 0.15 ne lit pas un carnet chiffré. **Remettre en clair…** d'abord.

## Windows Hello, ce que ça change

Sans l'option, seul le mot de passe maître ouvre le coffre. Avec elle, il y a une **seconde façon d'entrer** : qui connaît ton code PIN Windows et utilise ta session peut ouvrir le coffre.

- `hello.bin` contient la clé du coffre, chiffrée. Pour la lire, il faut une signature que Windows ne donne qu'après ton empreinte, ton visage ou ton code PIN. La clé de Windows ne quitte pas le PC.
- Le mot de passe maître n'est écrit nulle part, même chiffré. `vault.bin` ne change pas.
- `hello.bin` n'entre dans aucune sauvegarde. Copié sur un autre PC, il ne sert à rien.
- Un code PIN court protège moins bien qu'un long mot de passe maître. Un programme malveillant lancé dans ta session peut aussi afficher une demande Windows Hello : n'accepte que celle que tu viens de demander.

## Ce que Hublot fait sur le réseau

Il contacte seulement les machines de tes fiches, celles que tu indiques aux outils réseau, le VPN d'un dossier et, si tu l'utilises, Bitwarden par `bw`. À chaque démarrage, il demande aussi à GitHub le numéro de la dernière version, sans rien envoyer de ton carnet ni de ton PC. Il n'envoie aucune statistique et n'installe rien sans ton accord.

L'[état en direct](clients.md) est coupé au départ. Une fois activé, il teste le port des fiches du dossier toutes les 30 secondes.

## Les vérifications

- **SSH** : empreinte montrée avant le mot de passe ; clé changée refusée.
- **Rebond SSH** : clé de chaque serveur vérifiée ; tunnel ouvert sur ce PC seulement, le temps de l'onglet ; jamais de connexion directe à la place.
- **Proxmox et vCenter** : certificat inconnu montré avant tout envoi ; certificat changé signalé.
- **Web** : identifiants remplis seulement à l'adresse de la fiche ; certificat inconnu signalé, sauf si tu l'as accepté dans la [fiche](web.md).
- **OpenVPN** : Hublot donne à OpenVPN GUI le nom du profil, jamais un identifiant, et lit son journal pour connaître l'état. Voir [OpenVPN](openvpn.md).
- **Programmes externes** : hôte, utilisateur et domaine sont contrôlés, puis passés sans shell. Une fiche importée ne peut pas glisser une commande.

## Mettre Hublot à jour

Quand une version plus récente est publiée, Hublot l'annonce et **Installer la version…** (« Installer la… » en fenêtre étroite) apparaît en bas à gauche, à côté du numéro de version. Clique dessus pour lire les nouveautés, puis **Installer** ou **Plus tard**. Pour chercher toi-même : l'icône au même endroit, ou « mise à jour » dans la palette Ctrl+K.

![La nouvelle version, ses notes et le bouton Installer](img/mise-a-jour.png)

1. Hublot télécharge `hublot.exe` dans son dossier, sous le nom `hublot.exe.nouveau`.
2. Il contrôle sa taille et son empreinte SHA-256, celle que GitHub publie avec la version. Un fichier différent est effacé, jamais lancé.
3. Il prend la place de l'ancien exe. **Redémarrer maintenant** ferme Hublot et ouvre la nouvelle version. Tu peux attendre : rien ne change avant le redémarrage.

Si une étape échoue, la version en place reste en service. Les préversions ne sont jamais proposées.

> Cette empreinte prouve que le fichier est celui publié sur GitHub, et rien de plus : l'exe n'est pas signé. Elle ne protégerait pas d'un compte GitHub volé.

## Revenir à une version précédente

Une nouvelle version peut convertir le carnet. Elle garde l'ancien en `data.json.vN.bak`. Pour revenir de la 0.19.0 à la 0.18.2 : ferme Hublot, garde `data.json` de côté, renomme `data.json.v18.bak` en `data.json`, puis remets l'exe de la 0.18.2, disponible dans les versions publiées sur GitHub. Tu retrouves le carnet d'avant la mise à jour ; `vault.bin` ne change pas. Une version trop ancienne refuse d'enregistrer un carnet plus récent, pour ne pas l'abîmer.
