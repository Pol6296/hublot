# OpenVPN

Ein Eintrag vom Typ **OpenVPN** öffnet das Profil eines Kunden, zum Beispiel „VPN Armateur“, direkt aus Hublot. Die Verbindung baut **OpenVPN GUI** auf, das auch nach den Anmeldedaten fragt.

![Ein OpenVPN-Eintrag: Status des VPN und Schaltfläche zum Trennen](../img/de/openvpn.png)

## Was du brauchst

- **OpenVPN GUI**, mit OpenVPN für Windows installiert. Hublot installiert nichts und ändert seine Einstellungen nicht.
- Das `.ovpn`-Profil, das in OpenVPN GUI **bereits importiert** ist: Es erscheint in dessen Menü.

> **OpenVPN Connect** wird nicht unterstützt: Dieses Programm dokumentiert keine Möglichkeit, ein bestimmtes Profil aus einer anderen Software zu öffnen.

## Den Eintrag anlegen

1. **+ Neu › OpenVPN**, dann Name und Ordner angeben.
2. **Profil**: aus der Liste wählen oder über **Datei…**, wenn es bereits in den Ordnern von OpenVPN GUI liegt.
3. **Speichern**.

Hublot speichert nur den **Namen** des Profils. Es liest die `.ovpn`-Datei nicht, kopiert sie nicht und ändert sie nicht. Benutzername und Passwort bleiben in OpenVPN GUI.

Sind mehrere OpenVPN GUI installiert, wählst du unter **Einstellungen › Verbindungen › OpenVPN**, welches verwendet wird. Dort kannst du den Pfad auch von Hand angeben.

## Der angezeigte Status

| Status | Worauf sich Hublot stützt |
|---|---|
| Getrennt | Kein OpenVPN-Programm verwendet das Protokoll dieses Profils |
| Wird verbunden | OpenVPN läuft, hat den Tunnel aber noch nicht bestätigt, oder verbindet sich neu |
| Verbunden | Das Protokoll des Profils sagt, dass der Tunnel steht |
| Wird getrennt | Der Befehl ist erteilt, OpenVPN ist noch nicht fertig |
| Fehler | OpenVPN GUI hat abgelehnt, oder OpenVPN hat sich vorzeitig beendet |
| Status unbekannt | Das Protokoll ist nicht lesbar. Hublot rät nicht |

„Verbunden“ heißt, dass der Tunnel steht. Ein Server des Kunden kann trotzdem ausgeschaltet sein: Starte dann die [Diagnose](diagnostic.md) auf seinem Eintrag.

## Gut zu wissen

- Ein Doppelklick zu viel startet nichts erneut: Ein verbundenes oder gerade verbindendes Profil bleibt, wie es ist.
- **Trennen** beendet nur dieses Profil. Deine anderen VPNs bleiben offen, und das Schließen von Hublot trennt nichts.
- In einer **Startgruppe** setzt du den OpenVPN-Eintrag an die erste Stelle: Hublot wartet, bis die Verbindung steht, bevor es die nächsten öffnet.
- Wie du ein VPN automatisch mit den Sitzungen eines Kunden öffnest und trennst, steht unter [VPN des Kunden](clients.md).

> Diese Funktion wurde mit einem nachgebildeten OpenVPN GUI und einem isolierten OpenVPN-Tunnel auf einem einzigen PC getestet. Mit einem echten Kunden-VPN noch nicht, siehe [Was geprüft wurde](fiabilite.md).
