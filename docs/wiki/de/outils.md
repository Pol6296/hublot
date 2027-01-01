# Netzwerktools

Der Tab **Tools** neben **Verbindungen** in der linken Leiste bietet alle Werkzeuge mit einem Klick. Die Schaltfläche rechts neben **+ Neu** öffnet ihre Seite. Ist der Bereich **Tools** sichtbar, wiederholt die Seite sein Menü nicht. Sie sind in Hublot eingebaut und brauchen keine Administratorrechte, außer um ein Netzwerkprofil anzuwenden.

![Der Bereich Tools](../img/de/volet-outils.png)

![Die Netzwerktools](../img/de/outils.png)

| Werkzeug | Was es tut |
|---|---|
| Ping | Sendet vier Pings und zeigt die Antwortzeiten |
| Traceroute | Zeigt die Router auf dem Weg zu einem Host, Hop für Hop |
| Ports | Prüft TCP-Ports. Schreib `22, 80, 443-445` |
| DNS | Liefert die IP-Adressen hinter einem Namen |
| Wake-on-LAN | Schaltet eine Maschine über ihre MAC-Adresse ein |
| Subnetz | Berechnet Maske, Bereich, Broadcast und Zahl der Hosts |
| Netzwerkprofile | Ändert Adresse, Gateway und DNS eines Adapters mit einem Klick |
| Passwort | Erzeugt ein zufälliges Passwort, ohne es zu speichern |

- **Grauer Port**: geschlossen oder von einer Firewall gefiltert. Hublot kann das nicht unterscheiden.
- **Wake-on-LAN**: Die Maschine muss es im BIOS und in ihrer Netzwerkkarte erlauben. Die Broadcast-Adresse `255.255.255.255` verlässt das lokale Netzwerk nicht.

Zwei umfangreichere Werkzeuge öffnen sich an derselben Stelle: der [Multi-Ping](multiping.md) und der [Netzwerkscanner](scanner.md).

## Traceroute

Um herauszufinden, **wo** eine Verbindung zwischen deinem PC und einem Server verloren geht.

![Die Route zu einem Server, Hop für Hop](../img/de/route.png)

Gib einen Host ein und klicke auf **Route verfolgen**. Dieselbe Schaltfläche gibt es im Eintrag und in der [Diagnose](diagnostic.md). Hublot macht drei Versuche pro Hop, höchstens 30 Hops, über IPv4 oder IPv6. **Stoppen** bricht sofort ab.

- **„antwortet nicht“**: Dieser Router ignoriert die Anfrage, was häufig vorkommt. Die Messung läuft weiter, und nur der letzte Hop zählt wirklich.
- **Routing-Schleife**: Zwei Router schicken sich die Pakete gegenseitig zu. Das Problem liegt bei dem, der sie verwaltet.
- **Ziel nicht erreicht**: Vielleicht ignoriert der Server den Ping. Teste seine Ports.
- **Exportieren (CSV)** oder **Kopieren** halten die Tabelle für ein Ticket fest.

## Netzwerkprofile

Ein Profil speichert Einstellungen eines Netzwerkadapters: automatische (DHCP) oder feste Adresse, Maske, Gateway und DNS. Nur für IPv4.

![Die Netzwerkprofile](../img/de/profils-reseau.png)

Wähle oben den Adapter: Du siehst, was er gerade verwendet. Aufgelistet werden nur aktive Ethernet- und WLAN-Adapter. Ein VPN erscheint darin manchmal als Ethernet-Adapter: Lass ihn von seinem Programm einstellen.

**Ein Profil erstellen**

1. Klicke auf **Neues Profil** und gib ihm einen Namen.
2. Wähle **Automatische Adresse (DHCP)** oder **Feste Adresse** und fülle dann die Felder aus. Die Maske wird als `255.255.255.0`, `/24` oder `24` geschrieben. **Aktuelle Konfiguration übernehmen** holt die Einstellungen des gewählten Adapters.
3. Klicke auf **Speichern**. Der Adapter ändert sich noch nicht.

Drei Profile werden mitgeliefert: **DHCP**, **DHCP + Google-DNS** und **DHCP + Cloudflare-DNS**. Sie lassen sich nicht ändern, aber duplizieren.

**Ein Profil anwenden**

Klicke neben dem Profil auf **Anwenden**. Hublot zeigt das Vorher und Nachher und wartet dann auf deine Bestätigung. Offene Sitzungen und das VPN können dabei abbrechen.

Windows fragt dann nach der Zustimmung eines Administrators. Bei einem Konto ohne Rechte musst du ein Administratorkonto eingeben. Hublot selbst bleibt ohne Rechte. Lehnst du ab, ändert sich nichts.

Hublot liest den Adapter erneut aus und meldet den Erfolg nur, wenn er wirklich die gewünschten Einstellungen hat. Schlägt es fehl, stellt Hublot die vorherige Konfiguration wieder her und sagt dir, woran es lag.

**Wiederherstellen**

**Vorherige Konfiguration wiederherstellen** setzt die Einstellungen zurück, die der Adapter vor dem letzten Profil hatte, mit derselben Bestätigung. Hat der Adapter Einstellungen, die Hublot nicht zurücksetzen kann, warnt es dich vor dem Anwenden.
