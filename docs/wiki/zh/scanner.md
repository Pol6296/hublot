# Scanner réseau

Il trouve les équipements d'une ou plusieurs plages d'adresses et leurs ports ouverts.

![Le scanner réseau](../img/zh/scanner.png)

> Scanne seulement les réseaux dont tu as la charge. Un scan peut déclencher une alerte de sécurité.

## Plages et ports

Écris autant de plages que tu veux, une par ligne, en IPv4 : `192.168.1.0/24`, `10.0.0.1-10.0.0.50`, `10.0.0.1-50` ou une adresse seule. Elles sont scannées en une fois. Un scan accepte 65 536 adresses au plus.

| Préréglage | Ports |
|---|---|
| Rapide | 21, 22, 23, 25, 53, 80, 135, 139, 443, 445, 3389, 5900, 8080, 8443 |
| Web | 80, 443, 8000, 8008, 8080, 8443, 8888, 9443 |
| Windows | 135, 139, 445, 3389, 5985, 5986 |
| Ports les plus utilisés | Une centaine : systèmes, serveurs, bases de données, NAS, sauvegardes, hyperviseurs, imprimantes, caméras |
| Tous les ports | 1 à 65535, sur toutes les plages |

Avec plus de 1025 ports, Hublot travaille en deux temps : il cherche d'abord les équipements présents, puis teste tous les ports de chacun, quatre équipements à la fois. Un pare-feu qui ne répond pas rallonge le scan : compte jusqu'à quelques minutes par équipement. Un équipement qui ne répond ni au ping ni sur un port courant n'est pas trouvé.

## Ce qui est mesuré

- Un équipement est trouvé s'il répond au ping **ou** sur un des ports.
- Le nom vient du DNS inverse.
- L'adresse MAC n'est visible que sur ton réseau local. Le fabricant en est déduit, s'il figure dans la petite table intégrée.
- **Services** : version SSH, titre de la page web… Hublot n'écrit que sur les ports web et écoute seulement les autres.
- 64 adresses sont sondées en parallèle. Le délai par port est de 300 ms au départ.

## Avec le résultat

Chaque ligne permet de créer une fiche, d'ajouter l'équipement au [multi-ping](multiping.md), de tester ses 65 535 ports ou de préparer un Wake-on-LAN. Le type de la fiche est choisi selon les ports : 3389 donne RDP, 22 donne SSH, 443 ou 80 donne Web.

**Exporter (CSV)** enregistre le tableau, et **Modèles** garde les plages et les ports pour la prochaine fois.

## Comparer deux scans

1. À la fin d'un scan, clique sur **Enregistrer ce scan** et choisis le client.
2. Au scan suivant, enregistre-le aussi, puis clique sur **Comparer…**.
3. Choisis le scan **avant** et le scan **après**.

![La comparaison de deux scans](../img/zh/scans.png)

- Hublot liste les équipements apparus et disparus, les ports ouverts et fermés, et les adresses qui ont changé.
- Un équipement est reconnu par son adresse MAC, sinon par son IP. La dernière colonne dit laquelle a servi.
- Seules les adresses et les ports couverts par **les deux** scans sont comparés. Un message t'avertit s'ils diffèrent.
- Les scans sont gardés dans `scans.json`, à côté du carnet, et suivent les [sauvegardes](sauvegardes.md).
