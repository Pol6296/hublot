# Multi-ping

Il surveille plusieurs hôtes en continu, comme PingInfoView.

![Le multi-ping](img/multiping.png)

## Utilisation

1. Écris les hôtes, un par ligne, ou ajoute la fiche sélectionnée ou tout son dossier.
2. Règle l'intervalle et le délai d'attente.
3. **Démarrer**. Un clic sur un en-tête trie le tableau.

| Réglage | Départ | Limites |
|---|---|---|
| Intervalle | 5 s | 1 à 3600 s |
| Délai d'attente | 1000 ms | 100 à 10 000 ms |
| Nombre d'hôtes | | 256 au plus |

## Lire le tableau

- **État** : joignable, instable (un échec parmi les derniers pings), injoignable ou pas encore pingé.
- Temps du dernier ping, moyenne, TTL, pourcentage d'échec, dernier succès et dernier échec.
- La **courbe** montre les 60 dernières réponses.
- Après trois échecs de suite, le nom est résolu à nouveau : l'adresse a pu changer.

**Exporter (CSV)** ouvre directement dans Excel. **Réinitialiser les compteurs** garde les hôtes.

## Être prévenu d'une panne

**Me prévenir quand un hôte tombe ou revient** est coché au départ. Windows affiche une notification, même quand Hublot est réduit. Un clic dessus ramène Hublot sur le multi-ping.

- Une panne, c'est trois pings perdus de suite après au moins une réponse. Un hôte qui n'a jamais répondu n'est pas annoncé.
- Plusieurs hôtes touchés ensemble font une seule notification.
- La surveillance s'arrête quand tu fermes l'onglet ou Hublot.

> Le mode « Ne pas déranger » de Windows peut masquer ces notifications.

## Modèles

**Modèles** enregistre la liste et ses réglages sous un nom, pour la relancer d'un clic.

> Un pare-feu peut bloquer le ping d'une machine qui fonctionne. Vérifie alors un de ses ports avec les [outils réseau](outils.md).
