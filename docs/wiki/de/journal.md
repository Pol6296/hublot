# Protokolle

Hublot führt zwei Protokolle: eines für die Verbindungen, eines zum Untersuchen von Problemen.

## Verbindungsprotokoll

**Menü › Verbindungsprotokoll** zeigt, wer sich wann und wie lange verbunden hat.

![Das Verbindungsprotokoll](../img/de/journal.png)

- Jede Zeile enthält Beginn, Dauer, Eintrag, Ordner, verwendetes Konto und Windows-Benutzer.
- Filtere nach Ordner, Zeitraum oder Text. Die Summe der angezeigten Dauern wird berechnet.
- **Exportieren (CSV)** speichert die angezeigten Zeilen: praktisch, um einen Einsatz zu belegen.
- **Einsatzbericht** erstellt eine Seite für den Kunden, siehe unten.
- Ein Klick auf eine Zeile öffnet den Eintrag, falls er noch existiert.

Gut zu wissen:

- Eine Sitzung wird erfasst, wenn sie wirklich verbunden ist, nicht wenn sie scheitert.
- Auch eine außerhalb von Hublot geöffnete Verbindung wird erfasst, aber nur die Dauer von `mstsc` lässt sich verfolgen. Bei den anderen steht „unbekannt“.
- Das Protokoll liegt in `journal.jsonl`. Es enthält kein Passwort, ist aber nicht verschlüsselt.

## Einsatzbericht

1. Wähle den Ordner des Kunden, dann den Zeitraum. Auch die Suche zählt.
2. Klicke auf **Einsatzbericht** und speichere die Seite. Sie öffnet sich in deinem Browser.
3. Sende die Datei oder klicke auf **Drucken oder als PDF speichern**.

Der Bericht nennt Datum, Dauer, Namen des Eintrags und Windows-Benutzer jeder Verbindung. Er enthält weder Adresse noch Konto. Lies ihn vor dem Senden durch: Die Namen der Einträge stehen so darin, wie du sie geschrieben hast.

> **Einsatzzeit**: Zwei Verbindungen, die dieselbe Person gleichzeitig geöffnet hat, zählen nur einmal. Eine Verbindung ohne bekannte Dauer wird nicht gezählt, und der Bericht weist darauf hin.

## Technisches Protokoll

**Menü › Technisches Protokoll** hält fest, was in Hublot passiert: deine Aktionen, die Verbindungen, Fehler und Abstürze. Dort schaust du nach, wenn etwas nicht funktioniert.

![Das technische Protokoll](../img/de/technique.png)

- Der Filter **Fehler und Abstürze** führt direkt zum Problem. **Ohne Klicks** zeigt, was Hublot getan hat.
- Die Suche erfasst Meldung, Datum und Uhrzeit.
- Ein Klick auf eine Zeile kopiert sie. **Kopie speichern…** erstellt eine Textdatei mit den angezeigten Zeilen.
- Seine Zeilen bleiben in jeder gewählten Sprache französisch, außer den auf dem Bildschirm angezeigten Meldungen: So liest sich ein zur Hilfe verschicktes Protokoll immer gleich.
- Beim Schließen von Hublot wird jeder Schritt festgehalten: „Fermeture : enregistrement“, „Fermeture : onglets“… Meldet Windows, dass Hublot nicht mehr funktioniert, sagt die letzte Zeile, an welcher Stelle.
- Wurde Hublot unerwartet beendet, sagt es dir das beim nächsten Start, und das Protokoll enthält die Ursache, sofern sie bekannt ist.

| Typ | Was erfasst wird |
|---|---|
| Aktion | Klick auf eine Schaltfläche, ein Menü oder ein Kästchen, Befehl der Palette mit Strg+K |
| Info | Tab geöffnet oder geschlossen, Verbindung, Speichern des Notizbuchs, Tresor geöffnet oder gesperrt, Sicherung |
| Warnung | Abbruch mit neuem Versuch, abgelehnter Tresor, unerwartetes Beenden |
| Fehler | Jede auf dem Bildschirm angezeigte Fehlermeldung |
| Absturz | Interner Fehler von Hublot oder einer Windows-Komponente, mit der Stelle |

Gut zu wissen:

- Die Datei ist `hublot.log` neben `hublot.exe`. Bei 2 MB wird sie zu `hublot-ancien.log`, und eine neue beginnt: höchstens 4 MB insgesamt.
- Was du tippst, gelangt nie hinein. Was in einer Meldung wie ein Passwort oder Token aussieht, wird durch `***` ersetzt.
- Es enthält Namen und Adressen von Servern und ist nicht verschlüsselt. Lies eine Kopie durch, bevor du sie weitergibst.
- Was in einer Sitzung geschieht (SSH-Befehle, Klicks im Remotedesktop), wird nicht erfasst.
- Ein Stromausfall oder ein von Windows beendetes Programm hinterlässt keine Ursache: Gemeldet wird nur das unerwartete Beenden.
