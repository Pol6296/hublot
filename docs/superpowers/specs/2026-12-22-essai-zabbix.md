# Essai Zabbix et Grafana : conception

Essai isolé sur `exp/zabbix-grafana` (exe `0.9.0-zabbix.1`, fenêtre « Hublot ESSAI »). La demande de Pol vaut validation ;
ce document fixe seulement les choix qu'elle laissait ouverts.

## But
Voir l'état Zabbix de chaque fiche, ouvrir le bon serveur depuis un problème, afficher les dashboards Grafana dans Hublot et
sur une TV. L'essai doit pouvoir être jugé en 15 minutes puis effacé.

## Règles
- Lecture seule. Zabbix : `apiinfo.version`, `host.get`, `problem.get`, `trigger.get`, rien d'autre. Grafana : `GET` seulement.
- Jetons dans `vault.bin` (clé = identifiant du serveur), envoyés dans l'en-tête `Authorization`, jamais ailleurs.
- Aucune crate nouvelle, schéma de `data.json` et format du coffre inchangés, `main` intact.
- Sans serveur configuré : aucun appel réseau de supervision, aucun élément visible hors de la catégorie des Réglages.

## Choix pris
| Sujet | Choix | Raison |
|---|---|---|
| Client d'un serveur | Un serveur rattaché à un dossier ne concerne que les fiches de ce dossier et de ses sous-dossiers ; sans dossier, toutes. | Deux clients ont souvent les mêmes IP privées. |
| Association | Par adresse d'abord (IP ou DNS de l'hôte) ; par nom seulement si aucune adresse ne correspond. Plusieurs candidats : choix à la main, gardé dans `supervision.json`. | Simple et sans surprise. |
| Fiche sans hôte | Pas de pastille. | Rien à dire. |
| Version Zabbix | 7.0.x seulement ; les autres donnent un message clair. | Seule version visée. |
| Problèmes masqués | Zabbix les masque pendant une maintenance : la fiche affiche « maintenance », pas « OK ». | Jamais un faux vert. |
| Triggers désactivés | Leurs problèmes sont ignorés (`monitored`). Les problèmes dépendants restent visibles. | Un hôte en panne n'est jamais vert. |
| Serveur injoignable | Les derniers problèmes restent affichés, datés, sous un bandeau « état inconnu ». Les pastilles passent à « inconnu ». | |
| Coffre verrouillé et TV | Le coffre se verrouille après 15 min sans activité. La TV garde alors en mémoire **les seuls jetons de supervision** jusqu'à sa fermeture ; pastilles et onglet Problèmes passent à « inconnu ». Un verrouillage à la main (Ctrl+L) retire aussi les jetons de la TV. | Sans cela, la TV s'éteindrait au bout de 15 min ; garder le coffre ouvert serait pire. |
| Certificat refusé | Refusé par défaut. Accepté serveur par serveur : le jeton peut alors être lu par une machine qui se fait passer pour le serveur, l'écran le dit. | |
| Redirections | Refusées : le jeton ne part jamais vers une autre adresse. | |
| Grafana | Le jeton ne sert qu'à lister les dashboards. L'affichage utilise la connexion faite dans la page, gardée dans `webview/`. | |
| Permissions des dashboards | Toutes refusées, dans l'onglet comme sur la TV : une page Grafana compromise ne peut pas lire un mot de passe copié. | |
| Connexion Windows (NTLM) | WebView2 garde le réglage de Windows, comme pour les fiches web : un serveur de la zone intranet peut la demander. Non essayé. | La couper changerait aussi les fiches web. |
| Certificat d'un Grafana | L'accepter vaut pour la liste des dashboards ; leurs pages demandent un certificat reconnu par Windows. | WebView2 a son propre contrôle. |
| Kiosque | `?kiosk&refresh=1m`. La documentation lue ne décrit pas ce paramètre : à confirmer sur un vrai Grafana. | |
| TV | Fenêtre Windows à part, dans son propre fil, avec WebView2 : elle continue si Hublot est réduit. La page « Problèmes » murale est une page HTML locale, sans script ni réseau. | |
| Écran de la TV | Choisi à chaque lancement ; la playlist est gardée. | |
| Sauvegardes | `supervision.json` n'est pas ajouté aux sauvegardes planifiées. | Hors demande. |

## Non confirmé par la documentation
Réponse exacte de Zabbix à un jeton refusé, et paramètre de kiosque de Grafana. Les faux serveurs reproduisent la forme
attendue ; seul un essai sur de vrais serveurs le confirmera.

## Découpage
- `hublot-core::supervision` : `mod.rs` (types, configuration, erreurs, `Transport`), `zabbix.rs`, `grafana.rs`, `matching.rs`.
- `hublot::supervision` : `mod.rs` (état, relevés), `http.rs` (WinHTTP), `settings.rs`, `view.rs` (onglet Supervision),
  `wall.rs` (HTML mural), `tv.rs` (fenêtre TV).
- `tools/faux-serveurs/` : faux Zabbix et Grafana en Python, pour les essais.
