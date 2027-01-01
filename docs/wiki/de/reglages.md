# Einstellungen

Strg+, öffnet die Einstellungen, in sechs Kategorien gegliedert. Jede Änderung wird sofort gespeichert.

## Darstellung

**Sprache**: Französisch, Englisch, Deutsch, Spanisch, brasilianisches Portugiesisch, Russisch, Japanisch oder vereinfachtes Chinesisch. Der Wechsel gilt sofort, auch für das Wiki. Deine Einträge, Notizen und Ordner behalten die Wörter, die du geschrieben hast. Triffst du keine Wahl, bleibt ein bereits genutztes Notizbuch auf Französisch.

Elf Designs, sofort angewendet. **Wie Windows** folgt dem hellen oder dunklen Modus von Windows. Die Schaltfläche mit Sonne oder Mond oben rechts wechselt zwischen deinem letzten hellen und deinem letzten dunklen Design.

![Die Designs](../img/de/themes.png)

**Textgröße**: die gesamte Oberfläche von 80 bis 150 % und getrennt davon das Terminal von 9 bis 24. Strg und +, Strg und - ändern ebenfalls die erste. Hublot behält beide von einem Start zum nächsten.

**Linke Spalte**: drei Darstellungen, Klassisch, Kompakt und Komfort, siehe [Oberfläche](interface.md).

## Verbindungen

- **Sitzungen**: ob der Tab beim Abmelden geschlossen wird, siehe [RDP](rdp.md), und ob vor dem Schließen einer verbundenen Sitzung gefragt wird.
- **Beim Start die Sitzungen vom letzten Mal wieder öffnen**: fragen, immer oder nie, siehe unten.
- **Leistung**: ob die [Leistung eines Servers](fiches.md) gelesen wird, sobald sein Eintrag erscheint.
- **OpenVPN**: der Client, den die [OpenVPN](openvpn.md)-Einträge verwenden.
- **Terminal**: das Programm, mit dem SSH außerhalb von Hublot geöffnet wird.
- **Befehle zum externen Öffnen**: für VNC, Web und PowerShell, siehe [VNC und PowerShell](vnc.md).
- **SSH-Befehle**: die Schaltflächen über dem [Terminal](ssh.md).

## Sitzungen wieder aufnehmen

Hublot merkt sich die offenen Sitzungen, wenn du es schließt. Beim nächsten Start bietet es an, sie wieder zu öffnen: Kreuze an, welche du willst, dann **Wieder öffnen**. Über die Einstellung lassen sie sich auch ohne Nachfrage wieder öffnen, oder gar nicht.

![Das Angebot, die Sitzungen wieder zu öffnen](../img/de/reprise.png)

- Zuerst wird der Tresor geöffnet, falls eine Sitzung ihn braucht.
- Die Sitzungen öffnen sich nacheinander. Schlägt eine fehl, hält das die folgenden nicht auf.
- Ein gelöschter Eintrag oder einer mit dem Status „Gesperrt“ wird nicht angeboten.
- Nach einem Absturz ist das Angebot dasselbe. Hublot merkt sich weder Passwörter noch Sitzungsinhalte.

## Passwörter

Gemeinsame Konten, [Sperren des Tresors](coffre.md), [Verschlüsseln des Notizbuchs](securite.md), [Windows Hello](coffre.md), Bericht, [Bitwarden](bitwarden.md) und Abrufen aus [Remote Desktop Manager](import.md).

## Sicherungen

Siehe [Sicherungen](sauvegardes.md).

## System

- **Standby**: verhindert, dass der PC in den Energiesparmodus geht, solange Hublot offen ist, siehe unten.
- **Dateien**: der Speicherort des Notizbuchs, des Tresors und der beiden Protokolle.

## Standby verhindern

Solange Hublot offen ist, im Netzbetrieb wie im Akkubetrieb:

- der Bildschirm bleibt an, auch nach dem Sperren mit Windows+L;
- Zuklappen, Netzschalter und Energiespartaste versetzen den PC nicht mehr in den Standby. Eine auf „Herunterfahren“ eingestellte Taste behält ihre Funktion.

Dafür ändert Hublot die Energieoptionen von Windows. Die ursprünglichen Werte werden in `veille.json` gespeichert und beim Schließen von Hublot oder beim Herunterfahren von Windows wiederhergestellt. Nach einem Absturz geschieht das beim nächsten Start von Hublot.

> Schließe Hublot, bevor du den PC in eine Tasche steckst: Zugeklappt läuft er weiter und wird heiß.

In drei Fällen behält Windows die Kontrolle: **Start › Energie sparen** von Hand gewählt, ein fast leerer Akku und eine von deinem Unternehmen vorgegebene Richtlinie.

## Leistung

Der **Benchmark** führt sechs Tests mit fiktiven Daten aus. 1000 entspricht dem Referenz-PC: 2000 ist doppelt so schnell. Er misst den Prozessor, nicht die Anzeige und nicht das Netzwerk.

![Der Benchmark](../img/de/benchmark.png)

| Test | Wo du ihn spürst |
|---|---|
| Unscharfe Suche | Strg+K und der Filter des Baums |
| JSON schreiben und lesen | Start und jede Änderung |
| Ordnerbaum | Wenn sich der Baum ändert |
| Erzeugen von .rdp-Dateien | Bei einer Verbindung nicht wahrnehmbar |
| Verschlüsselter Tresor | Entsperren, absichtlich langsam |
| Auswerten eines RDM-Exports | Während eines Umzugs |

Fünf **Optimierungen** sind anfangs ausgeschaltet. Keine verändert Windows.

| Optimierung | Was sie kostet |
|---|---|
| Hublot vor anderen Programmen bevorzugen | Die anderen können etwas langsamer werden |
| Volle Geschwindigkeit im Hintergrund behalten | Etwas mehr Akkuverbrauch |
| Leistungsstärkste Grafikkarte verwenden | Akku, Wärme und Speicher; wirkt beim nächsten Start |
| Animationen ausschalten | Fenster erscheinen abrupter. Sie sind auch aus, wenn Windows sie ausschaltet |
| PC seltener messen | Die untere Leiste wird alle 10 statt alle 2 Sekunden aktualisiert |
