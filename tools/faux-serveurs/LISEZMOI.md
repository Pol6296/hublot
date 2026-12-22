# Faux serveurs Zabbix et Grafana

Pour les essais seulement. Python 3 (bibliothèque standard), écoute sur `127.0.0.1` seulement. Toutes les données sont fictives.

```
python faux.py --zabbix 18080 --grafana 13000 --tls 18443
python faux.py --verifie
```

`--tls` est facultatif : même Zabbix en HTTPS, certificat auto-signé neuf à chaque lancement (`openssl` requis, celui de Git
convient ; le dossier temporaire est effacé aussitôt le certificat chargé). Arrêt par Ctrl+C.

| Serveur | Adresse | Jeton |
|---|---|---|
| Zabbix 7.0.5 | `http://127.0.0.1:18080` | `jeton-fictif-zabbix` |
| Zabbix, HTTPS | `https://127.0.0.1:18443` | `jeton-fictif-zabbix` |
| Grafana | `http://127.0.0.1:13000` | `jeton-fictif-grafana` |

## Pilotage, sur tous les ports

- `GET /_scenario/<nom>` change le scénario à chaud, pour tous les serveurs à la fois.
- `GET /_journal` : requêtes reçues (`serveur`, `methode`, `authorization` présent ou non, `refusee`). Aucune valeur de jeton.

| Scénario | Zabbix | Grafana |
|---|---|---|
| `normal` | 12 hôtes, 11 problèmes dont 1 d'un trigger désactivé | 5 dashboards, 3 dossiers |
| `vide` | hôtes présents, aucun problème | aucun dashboard |
| `gros` | 500 problèmes | 500 dashboards |
| `refuse` | jeton refusé | 401 sur `/api/search` |
| `lent` | réponse après 30 s | idem, pages comprises |
| `invalide` | JSON cassé | JSON cassé sur `/api/search` |
| `version` | annonce 7.2.1 | inchangé |
| `coupe` | connexion fermée sans réponse | idem, pages comprises |
| `memeip` | `srv-ad01` et `srv-compta` en `192.0.2.10` | inchangé |

## Ce que les faux serveurs imposent

- Zabbix : `POST /api_jsonrpc.php`, seulement `apiinfo.version` (sans `Authorization`), `host.get`, `problem.get` et
  `trigger.get`, avec exactement les paramètres envoyés par Hublot.
- Grafana : `GET /api/search` (`type`, `limit`, `page`), `/api/health`, `/login` (bouton seul, cookie d'une semaine),
  `/logout`, `/d/<uid>/<slug>` (sans en-tête avec `kiosk` ; sans cookie, passage par `/login`).

## Hypothèses à confirmer sur de vrais serveurs

- La réponse de Zabbix à un jeton refusé n'est pas documentée. Supposée ici : HTTP 200, code `-32602`, message
  `Invalid params.`, data `Not authorized.`
- Le paramètre `kiosk` de Grafana est imité, pas vérifié.
