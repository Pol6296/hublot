# Multi-Ping

Er überwacht mehrere Hosts dauerhaft, wie PingInfoView.

![Der Multi-Ping](../img/de/multiping.png)

## Bedienung

1. Schreib die Hosts untereinander, einen pro Zeile, oder füge den ausgewählten Eintrag oder seinen ganzen Ordner hinzu.
2. Stelle Intervall und Zeitlimit ein.
3. **Starten**. Ein Klick auf eine Spaltenüberschrift sortiert die Tabelle.

| Einstellung | Vorgabe | Grenzen |
|---|---|---|
| Intervall | 5 s | 1 bis 3600 s |
| Zeitlimit | 1000 ms | 100 bis 10.000 ms |
| Zahl der Hosts | | höchstens 256 |

## Die Tabelle lesen

- **Status**: erreichbar, instabil (ein Fehlschlag unter den letzten Pings), nicht erreichbar oder noch nicht angepingt.
- Zeit des letzten Pings, Mittelwert, TTL, Fehlerquote, letzter Erfolg und letzter Fehlschlag.
- Die **Kurve** zeigt die letzten 60 Antworten.
- Nach drei Fehlschlägen in Folge wird der Name erneut aufgelöst: Die Adresse könnte sich geändert haben.

**Exportieren (CSV)** öffnet sich direkt in Excel. **Zähler zurücksetzen** behält die Hosts.

## Bei einem Ausfall gewarnt werden

**Melden, wenn ein Host ausfällt oder zurückkehrt** ist anfangs aktiviert. Windows zeigt eine Benachrichtigung, auch wenn Hublot minimiert ist. Ein Klick darauf holt Hublot mit dem Multi-Ping nach vorn.

- Ein Ausfall sind drei verlorene Pings in Folge nach mindestens einer Antwort. Ein Host, der nie geantwortet hat, wird nicht gemeldet.
- Mehrere gleichzeitig betroffene Hosts ergeben eine einzige Benachrichtigung.
- Die Überwachung endet, wenn du den Tab oder Hublot schließt.

> Der Windows-Modus „Nicht stören“ kann diese Benachrichtigungen ausblenden.

## Vorlagen

**Vorlagen** speichert die Liste und ihre Einstellungen unter einem Namen, um sie mit einem Klick erneut zu starten.

> Eine Firewall kann den Ping einer funktionierenden Maschine blockieren. Prüfe dann einen ihrer Ports mit den [Netzwerktools](outils.md).
