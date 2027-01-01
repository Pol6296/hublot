# Sicherungen

**Einstellungen › Sicherungen** kopiert deine Daten in einen oder mehrere Ordner: ein anderes Laufwerk, eine Freigabe, OneDrive, Google Drive.

![Die Einstellungen der Sicherungen](../img/de/sauvegardes.png)

## Einstellungen eines Ziels

- **Zeitplan**: täglich zu einer festen Uhrzeit oder in regelmäßigen Abständen.
- **Aufbewahrung**: die Zahl der behaltenen Kopien. Die ältesten werden gelöscht, und zwar nur die von Hublot erstellten.
- **Jetzt sichern** startet sofort eine Kopie.
- Der letzte Erfolg oder Fehler wird angezeigt. Ein Fehlschlag löst auch eine Benachrichtigung aus.

Die Zeitpläne werden alle 30 Sekunden geprüft, solange Hublot offen ist. Eine verpasste Sicherung wird beim nächsten Start nachgeholt. Eine fehlgeschlagene Sicherung wird nach 30 Minuten erneut versucht.

## Wissen, ob deine Sicherungen gut sind

Die **untere Leiste** warnt, wenn keine Sicherung geplant ist oder die letzte fehlt, fehlschlägt, zu alt oder beschädigt ist. Ein Klick öffnet diese Seite.

Hublot liest die letzte Kopie jedes Ziels nach dem Erstellen, beim Start und danach alle 12 Stunden erneut: Dateien vorhanden, Inhalt identisch mit dem Original, Notizbuch lesbar, Tresor erkannt. Die Zeile **Prüfung** zeigt das Ergebnis. **Prüfen** wiederholt diese Kontrolle.

Die **letzten 20 Versuche** jedes Ziels werden aufbewahrt, mit dem Grund jedes Fehlschlags.

| | Was das beweist |
|---|---|
| Prüfung der Kopie | Die Dateien sind vorhanden, unversehrt und lesbar |
| Testwiederherstellung | Das Notizbuch lässt sich vollständig lesen, und der Tresor öffnet sich mit deinem Masterpasswort |

Nur der Test beweist, dass du zurückkehren kannst. Hublot zeigt das Datum des letzten vollständigen Tests an und schlägt nach 90 Tagen vor, ihn zu wiederholen.

> Sicherungen von vor Version 0.15 haben keine Prüfsummen. Hublot prüft, ob sie lesbar sind, kann aber nicht sagen, ob sich ein Byte geändert hat.

## Inhalt

Jede Kopie ist ein Ordner `hublot-YYYYMMDD-HHMMSS` mit dem Notizbuch, dem stets verschlüsselten Tresor, dem Verbindungsprotokoll, den gespeicherten Scans, den importierten Symbolen und der SHA-256-Prüfsumme jeder Datei. Ist das [Notizbuch verschlüsselt](securite.md), ist es auch seine Kopie. Sie wird unter einem temporären Namen geschrieben, geprüft und dann umbenannt. Die Einstellungsseite zeigt an, was verschlüsselt ist und was nicht.

Nicht kopiert werden: das technische Protokoll, das Layout der Bereiche und die von den Webseiten gespeicherten Anmeldungen.

## Alte Kopien des Notizbuchs

Hublot kopiert das Notizbuch vor jeder Formatänderung, neben die exe (`data.json.vN.bak`). Nach einem Update bietet es einmal an, die ältesten zu löschen. **Einstellungen › Sicherungen › Alte Kopien des Notizbuchs** erledigt das, wann du willst.

![Die Liste der zu löschenden Kopien](../img/de/copies.png)

Die **zwei neuesten** bleiben immer erhalten, ebenso die, mit der du zur vorherigen Version zurückkehren kannst. Ohne deine Zustimmung wird nichts gelöscht. Eine Kopie in einem neueren Format als dein Hublot wird nie zum Löschen angeboten.

## Wiederherstellen

**Einstellungen › Sicherungen › Sicherung wiederherstellen…** setzt Notizbuch und Tresor auf ein früheres Datum zurück.

![Die Liste der wiederherstellbaren Sicherungen](../img/de/restaurer.png)

1. Schließe deine Sitzungen und wähle dann ein Datum aus der Liste. **Ordner wählen…** dient für ein anderes Laufwerk oder wenn das Notizbuch nicht lesbar ist.
2. **Test starten** liest alles, ohne etwas zu ersetzen. Mit dem Masterpasswort von damals öffnet er auch den Tresor der Sicherung. Ohne dieses sagt er es.
3. **Weiter**, lies, was sich ändern wird, dann **Wiederherstellen**.
4. Öffne den Tresor mit dem Masterpasswort **vom Tag der Sicherung**.

- Der aktuelle Stand wird zuerst nach `avant-restauration/` neben `hublot.exe` kopiert. Er erscheint in derselben Liste, damit du zurückkehren kannst. Die letzten fünf Kopien werden behalten.
- Eine beschädigte oder unvollständige Sicherung ist als **unbrauchbar** markiert und kann nicht gewählt werden.
- Schlägt das Schreiben unterwegs fehl, wird der vorherige Stand wiederhergestellt.
- Eine Sicherung aus der Zeit vor dem Verschlüsseln des Notizbuchs stellt es unverschlüsselt wieder her. Hublot warnt dich.
- Das Verbindungsprotokoll und die Sicherungsziele bleiben die von heute.
- Eine Sicherung, die mit einer neueren Version von Hublot erstellt wurde, wird abgelehnt.

## Von Hand

Startet Hublot nicht mehr, schließe es, behalte eine Kopie des Ordners und kopiere dann `data.json`, `vault.bin`, `journal.jsonl`, `scans.json` und `icons/` aus der Sicherung neben `hublot.exe`.
