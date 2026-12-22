# Essai de Zabbix et Grafana dans Hublot

Version d'essai `0.9.0-zabbix.1`. Elle ne remplace pas ta version stable et peut s'effacer sans trace (partie 3).
Elle ne fait que **lire** : aucun problème n'est acquitté, rien n'est modifié dans Zabbix ni dans Grafana.

> Essayée seulement avec de faux serveurs. Ton premier branchement sera le premier essai sur un vrai Zabbix et un vrai Grafana.

## 1. Démarrer

### Lancer l'essai
Ouvre `C:\Users\FRLIUPLO\Apps\Hublot-Test\hublot-zabbix-test.exe`. Le titre de la fenêtre est « Hublot ESSAI ».

Le carnet y est vide. Pour essayer les pastilles, crée une ou deux fiches, ou copie ton `data.json` dans ce dossier avant de lancer
l'essai : ta version stable garde le sien. Crée ensuite un coffre de test avec le cadenas : c'est là que vont les jetons.

### Créer un jeton Zabbix en lecture seule
Il faut Zabbix **7.0**. Les libellés sont ceux de l'interface en anglais.

1. **Users › User roles › Create user role**, de type `User`. Dans la partie API, laisse l'accès activé, choisis **Allow list** et
   ajoute `host.get`, `problem.get` et `trigger.get`.
2. **Users › User groups › Create user group**. Onglet **Host permissions** : ajoute les groupes d'hôtes à voir, avec **Read**.
3. **Users › Users › Create user** : mets-le dans ce groupe et donne-lui ce rôle.
4. **Users › API tokens › Create API token** : choisis cet utilisateur et une date d'expiration.
5. Copie le jeton tout de suite : Zabbix ne le montre qu'une fois.

### Créer un jeton Grafana en lecture seule
1. **Administration › Users and access › Service accounts › Add service account**.
2. Donne-lui le rôle **Viewer**.
3. **Add service account token › Generate token**, puis copie-le.

Ce jeton sert seulement à lister les dashboards. Pour les afficher, tu te connectes une fois dans la page Grafana ouverte par
Hublot. Un compte Viewer suffit. N'active pas l'accès anonyme.

### Ajouter un serveur
1. **Réglages › Supervision › Ajouter un serveur**.
2. Donne le nom, l'URL (`https://…`, celle que tu tapes dans ton navigateur) et le jeton.
3. Si le serveur ne concerne qu'un client, choisis son **dossier** : deux clients peuvent avoir les mêmes IP.
4. **Tester la connexion**, puis enregistre.

Certificat non reconnu : la connexion est refusée. Tu peux l'accepter pour ce serveur, mais une machine qui se ferait passer pour
lui pourrait alors lire le jeton.
Pour Grafana, ce choix vaut seulement pour la liste : l'affichage d'un dashboard demande un certificat reconnu par Windows.

### Lire les pastilles
| Forme | Sens |
|---|---|
| Rond plein | aucun problème connu |
| Triangle | problème ; la gravité est au survol |
| Barre | hôte en maintenance |
| Anneau vide | état inconnu : serveur injoignable, coffre verrouillé ou relevé trop ancien |
| `?` | plusieurs hôtes possibles : ouvre la fiche et choisis |
| Rien | aucun hôte Zabbix ne correspond à cette fiche |

### Lancer la TV
1. Menu › **Supervision › Mode TV**.
2. Choisis l'écran, ajoute « Problèmes » et tes dashboards, règle la durée de chacun.
3. **Lancer**. Si Grafana demande une connexion, fais-la une fois sur l'écran de la TV.
4. **Échap** quitte, quand la TV a le focus. Le bouton **Arrêter** marche depuis Hublot.

Le coffre se verrouille toujours après 15 minutes sans activité. La TV continue, car elle garde en mémoire les seuls jetons de
supervision. Si tu verrouilles le coffre toi-même, la TV passe à « état inconnu ».

## 2. Juger

### L'essai de 15 minutes
| Temps | À faire |
|---|---|
| 3 min | Ajoute un Zabbix et regarde les pastilles des fiches d'un client. Sont-elles justes ? |
| 3 min | Ouvre « Problèmes » et connecte-toi à un serveur par un double-clic. |
| 2 min | Coupe le réseau une minute : tout doit passer à « inconnu », rien ne doit rester vert. |
| 3 min | Ouvre un dashboard Grafana dans Hublot. |
| 4 min | Lance la TV avec deux pages et recule de 3 mètres. |

**La comparaison** : crée aussi une fiche **Web** ordinaire vers ton dashboard, avec `?kiosk` à la fin de l'adresse. C'est possible
dès aujourd'hui dans ta version stable, sans rien installer.

### Cinq questions
1. Les pastilles t'ont-elles appris quelque chose avant que tu ouvres Zabbix ?
2. T'es-tu connecté à un serveur depuis « Problèmes » plus vite que d'habitude ?
3. La TV fait-elle mieux qu'un navigateur en plein écran avec une playlist Grafana ?
4. Tes clients ont-ils presque tous un Zabbix 7.0 joignable depuis ton PC, sans changer de VPN ?
5. Laisserais-tu cet affichage allumé tous les jours ?

- **4 ou 5 oui** : l'intégration mérite une vraie version.
- **2 ou 3 oui** : garde seulement la partie qui a servi.
- **0 ou 1 oui** : la fiche Web suffit. Efface l'essai.

## 3. Effacer

Ferme « Hublot ESSAI », puis lance ces commandes dans PowerShell, dans l'ordre. Elles suppriment aussi le coffre de test et ses
jetons. Ta version stable et `main` ne sont pas touchés.

La pré-version et son tag :
```powershell
& "C:\Program Files\GitHub CLI\gh.exe" release delete v0.9.0-zabbix.1 -R Pol6296/hublot --cleanup-tag --yes
```
Le dossier de travail, puis la branche locale, la branche distante et le tag local :
```powershell
$depot = "C:\Users\FRLIUPLO\AppData\Local\Claude-Data\claude_pzs8sxrjxfjjc\scratch-workspaces\0b4c7d14-0380-471e-af62-5347d85a3ae6\01a30566-e09c-465d-a25d-18fcce4cc19f\scratch-2026-12-21-753052\relais"
git -C $depot worktree remove --force "C:\Users\FRLIUPLO\AppData\Local\Claude-Data\claude_pzs8sxrjxfjjc\scratch-workspaces\0b4c7d14-0380-471e-af62-5347d85a3ae6\01a30566-e09c-465d-a25d-18fcce4cc19f\scratch-2026-12-21-753052\hublot-essai"
git -C $depot branch -D exp/zabbix-grafana
git -C $depot push origin --delete exp/zabbix-grafana
git -C $depot tag -d v0.9.0-zabbix.1
```
L'exe de test, son coffre et le dossier de compilation :
```powershell
Remove-Item -Recurse -Force "C:\Users\FRLIUPLO\Apps\Hublot-Test"
Remove-Item -Recurse -Force "C:\Users\FRLIUPLO\AppData\Local\Temp\zx"
```
Pense enfin à révoquer les jetons créés dans Zabbix (**Users › API tokens**) et dans Grafana (**Service accounts**).
