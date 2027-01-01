# Tresor und Passwörter

Der Tresor verschlüsselt alle deine Passwörter in `vault.bin`, mit einem **Masterpasswort**, das nur du kennst.

![Anlegen des Tresors](../img/de/coffre.png)

> Ohne das Masterpasswort sind die Passwörter nicht wiederherstellbar. Es gibt keine Hintertür.

## Im Alltag

- Hublot fragt nach dem Masterpasswort bei der ersten Verbindung, die es braucht, oder schon beim Start, wenn das Kästchen „nur beim Start“ angehakt ist.
- Der Tresor sperrt sich selbst nach **3 Stunden** ohne Aktivität, beim Sperren von Windows, oder sofort mit Strg+L oder dem Schloss.
- Unter **Einstellungen › Passwörter** stellst du diese Zeit mit einem Schieberegler ein, von 5 Minuten bis 8 Stunden. Das Kästchen **Masterpasswort nur beim Start abfragen** ersetzt ihn.
- **Nur beim Start**: Mit diesem Kästchen bleibt der Tresor offen, bis Hublot geschlossen wird, auch wenn Windows gesperrt ist. Sperre ihn mit Strg+L, wenn du den PC jemand anderem überlässt.
- **Anzeigen** zeigt das Passwort eines Eintrags 30 Sekunden lang, siehe [Einträge](fiches.md).
- Der Tresor behält auch die fünf früheren Passwörter jedes Eintrags und jedes Kontos, genauso verschlüsselt, siehe [Einträge](fiches.md).
- Das Sperren löscht die Passwörter aus dem Arbeitsspeicher. Offene Sitzungen laufen weiter; um eine weitere zu öffnen oder eine getrennte wiederherzustellen, fragt Hublot erneut nach dem Masterpasswort.
- **Menü › Masterpasswort ändern…** verschlüsselt den ganzen Tresor neu.

## Mit Windows Hello öffnen

**Einstellungen › Passwörter › Windows Hello › Aktivieren…** Dann öffnet dein Fingerabdruck, dein Gesicht oder deine Windows-PIN den Tresor. Optional und anfangs ausgeschaltet.

![Die Aktivierung von Windows Hello](../img/de/hello.png)

> **Noch nie auf einem echten PC getestet**, nur in der Simulation. Behalte dein Masterpasswort gut: Es öffnet den Tresor immer.

- Hublot fragt nach dem Masterpasswort, um die Option zu aktivieren, dann bittet Windows dich zwei- oder dreimal um Bestätigung.
- Das Tresorfenster zeigt danach eine Schaltfläche **Windows Hello**. Wird die Abfrage abgebrochen, ist sie gesperrt oder gestört, kannst du weiterhin das Masterpasswort eingeben.
- Die Option schaltet sich von selbst aus, wenn du das Masterpasswort änderst oder eine Sicherung wiederherstellst. Sie wandert nicht mit Hublot auf einen anderen PC.
- **Ausschalten**, an derselben Stelle, löscht `hello.bin` und den von Windows aufbewahrten Schlüssel.

Was sich dadurch für die Sicherheit ändert: siehe [Dateien und Sicherheit](securite.md).

## Verschlüsselung

| Element | Wahl |
|---|---|
| Schlüssel | Argon2id, 64 MB Speicher, 3 Durchläufe, Salt von 16 Byte |
| Verschlüsselung | XChaCha20-Poly1305, neue Nonce von 24 Byte bei jedem Schreiben |
| Schreiben | Temporäre Datei, dann Ersetzen: Ein Stromausfall hinterlässt keinen beschädigten Tresor |

Ein falsches Passwort und eine veränderte Datei ergeben denselben Fehler: Die Verschlüsselung erlaubt keine Unterscheidung.

## Passwortbericht

**Menü › Passwortbericht** prüft den ganzen Tresor auf diesem PC. Jedes Passwort erhält für sich eine Bewertung von 0 bis 4: **Schwach** (0 oder 1), **Mittel** (2) oder **Stark** (3 oder 4). Auch Passwörter, die seit über einem Jahr unverändert sind, werden gemeldet.

![Der Passwortbericht](../img/de/bilan.png)

Die Bewertung schätzt, wie viele Versuche nötig sind, um das Passwort zu erraten. Sie berücksichtigt die Länge, häufige Wörter, Datumsangaben, Wiederholungen und Tastenfolgen.

- Sie hängt nur vom Passwort ab: Die anderen Einträge zählen nicht.
- Alles wird auf diesem PC berechnet. Hublot fragt keinen Dienst ab: Es weiß nicht, ob ein Passwort schon einmal geleakt wurde.
- Ein Eintrag ohne Passwort im Tresor hat keine Bewertung. Bei gesperrtem Tresor wird nichts angezeigt.

Ein Klick auf eine Zeile öffnet den Eintrag oder das Konto zum Korrigieren.
