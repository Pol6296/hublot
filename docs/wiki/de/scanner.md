# Netzwerkscanner

Er findet die Geräte eines oder mehrerer Adressbereiche und ihre offenen Ports.

![Der Netzwerkscanner](../img/de/scanner.png)

> Scanne nur Netzwerke, für die du verantwortlich bist. Ein Scan kann einen Sicherheitsalarm auslösen.

## Bereiche und Ports

Schreib so viele Bereiche, wie du willst, einen pro Zeile, in IPv4: `192.168.1.0/24`, `10.0.0.1-10.0.0.50`, `10.0.0.1-50` oder eine einzelne Adresse. Sie werden in einem Durchgang gescannt. Ein Scan nimmt höchstens 65.536 Adressen an.

| Voreinstellung | Ports |
|---|---|
| Schnell | 21, 22, 23, 25, 53, 80, 135, 139, 443, 445, 3389, 5900, 8080, 8443 |
| Web | 80, 443, 8000, 8008, 8080, 8443, 8888, 9443 |
| Windows | 135, 139, 445, 3389, 5985, 5986 |
| Häufigste Ports | Rund hundert: Systeme, Server, Datenbanken, NAS, Sicherungen, Hypervisoren, Drucker, Kameras |
| Alle Ports | 1 bis 65535, in allen Bereichen |

Bei mehr als 1025 Ports arbeitet Hublot in zwei Stufen: Es sucht zuerst die vorhandenen Geräte und prüft dann alle Ports jedes Geräts, vier Geräte gleichzeitig. Eine Firewall, die nicht antwortet, verlängert den Scan: Rechne mit bis zu einigen Minuten pro Gerät. Ein Gerät, das weder auf den Ping noch an einem gängigen Port antwortet, wird nicht gefunden.

## Was gemessen wird

- Ein Gerät gilt als gefunden, wenn es auf den Ping **oder** an einem der Ports antwortet.
- Der Name stammt aus dem Reverse-DNS.
- Die MAC-Adresse ist nur in deinem lokalen Netzwerk sichtbar. Daraus wird der Hersteller abgeleitet, sofern er in der kleinen eingebauten Tabelle steht.
- **Dienste**: SSH-Version, Titel der Webseite… Hublot schreibt nur auf den Web-Ports und hört bei den anderen nur zu.
- 64 Adressen werden parallel abgefragt. Das Zeitlimit pro Port beträgt anfangs 300 ms.

## Mit dem Ergebnis arbeiten

In jeder Zeile kannst du einen Eintrag anlegen, das Gerät zum [Multi-Ping](multiping.md) hinzufügen, seine 65.535 Ports prüfen oder ein Wake-on-LAN vorbereiten. Der Typ des Eintrags richtet sich nach den Ports: 3389 ergibt RDP, 22 ergibt SSH, 443 oder 80 ergibt Web.

**Exportieren (CSV)** speichert die Tabelle, und **Vorlagen** merkt sich Bereiche und Ports für das nächste Mal.

## Zwei Scans vergleichen

1. Klicke am Ende eines Scans auf **Scan speichern** und wähle den Kunden.
2. Speichere auch den nächsten Scan und klicke dann auf **Vergleichen…**.
3. Wähle den Scan **vorher** und den Scan **nachher**.

![Der Vergleich zweier Scans](../img/de/scans.png)

- Hublot listet die neuen und verschwundenen Geräte, die geöffneten und geschlossenen Ports und die geänderten Adressen auf.
- Ein Gerät wird an seiner MAC-Adresse erkannt, sonst an seiner IP. Die letzte Spalte sagt, welche verwendet wurde.
- Verglichen werden nur Adressen und Ports, die **beide** Scans abdecken. Eine Meldung warnt dich, wenn sie sich unterscheiden.
- Die Scans werden in `scans.json` neben dem Notizbuch gespeichert und sind in den [Sicherungen](sauvegardes.md) enthalten.
