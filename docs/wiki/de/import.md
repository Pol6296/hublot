# Von RDM, mRemoteNG oder KeePass umsteigen

Zuerst Remote Desktop Manager (RDM), weiter unten dann mRemoteNG und KeePass.

Der Umstieg von RDM geschieht in drei Schritten, in dieser Reihenfolge. **Die Passwörter kommen zuletzt, separat.**

1. Aus RDM exportieren, ohne die Datei zu verschlüsseln.
2. Diese Datei in Hublot importieren.
3. Die Passwörter abrufen.

Hublot zeigt diese drei Schritte beim ersten Start, unter **Menü › Von RDM umziehen…**, unter **Menü › Verbindungen importieren…** und unter **Einstellungen › Passwörter**. Du kannst nach Schritt 2 aufhören und später weitermachen.

![Die drei Schritte](../img/de/migration.png)

## 1. Aus RDM exportieren, ohne die Datei zu verschlüsseln

1. Öffne in RDM **Datei › Exportieren › Tresor exportieren (.rdm)**.
2. Setze das Häkchen bei **Anmeldedaten einschließen**.
3. **Setze kein Häkchen bei „Mit dem Hauptschlüssel verschlüsseln“**: Hublot könnte nichts lesen.

Diese Namen können je nach RDM-Version etwas abweichen. Auf Englisch: **File › Export › Export vault (.rdm)**, **Include credentials** und **Encrypt with the master key**. **Tresor exportieren (.xml)** liefert denselben Inhalt und eignet sich auch.

Die Datei ist nicht verschlüsselt: Lösche sie, wenn du fertig bist.

## 2. Diese Datei in Hublot importieren

Klicke auf **Ich habe meine Datei: auswählen**. Nichts wird hinzugefügt, bevor du auf **Importieren** klickst.

![Die Vorschau vor dem Import](../img/de/import.png)

Unter **Menü › Verbindungen importieren…** kannst du in der Vorschau Einträge abwählen, alles in einen Ordner legen und festlegen, was mit Duplikaten geschieht: überspringen, den vorhandenen Eintrag ergänzen oder trotzdem importieren. Dieser Tab akzeptiert auch eine `.csv`- oder `.rdp`-Datei, die `confCons.xml` von mRemoteNG, eine KeePass-Datenbank `.kdbx` und den JSON-Export von Hublot.

| In RDM | In Hublot |
|---|---|
| RDP | RDP |
| SSH, PuTTY, SSH-Tunnel | SSH |
| VNC | VNC |
| Webbrowser | Web |
| Remote-PowerShell | PowerShell |
| Ordner | Ordner |

Anmeldedaten, Dokumente und andere Typen haben keine Entsprechung. Sie werden aufgelistet und dann ausgelassen.

Am Ende sagt Hublot, was noch zu tun ist: „12 Einträge importiert, 9 Passwörter abzurufen“.

## 3. Die Passwörter abrufen

Das ist ein eigener Schritt: Der Export genügt nicht, denn RDM verschlüsselt darin die Passwörter. Hublot fragt sie direkt bei RDM auf diesem PC ab und legt sie in deinem Tresor ab.

Klicke auf **Passwörter jetzt abrufen**. Hublot öffnet deinen Tresor, prüft dann diesen PC und sagt, was fehlt:

| Nötig ist | So installierst du es |
|---|---|
| Remote Desktop Manager | Starte Hublot auf dem PC, auf dem du RDM verwendest |
| PowerShell 7.6 oder neuer | Im Terminal: `winget install --id Microsoft.PowerShell --source winget` |
| Das Devolutions-Modul | In PowerShell 7: `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force` |

Installiere, was fehlt, klicke auf **Erneut prüfen** und dann auf **Abrufen**.

Die Passwörter gehen direkt von RDM in den Tresor, ohne Zwischendatei. Nur Einträge ohne Passwort werden ergänzt. Haben mehrere gleichnamige RDM-Einträge unterschiedliche Passwörter, bleibt der Eintrag leer und wird gemeldet.

Bricht das Auslesen unterwegs ab, bleibt das bereits im Tresor Gespeicherte dort. **Erneut versuchen** fragt nur nach dem, was fehlt.

## Meine Passwörter fehlen

Direkt nach dem Import ist das normal: Schritt 3 steht noch aus.

- **Hublot zeigt „9 Passwörter abzurufen“**, auf der Startseite und in der Statusleiste. Klicke darauf und folge Schritt 3. Die Erinnerung bleibt bis zum letzten Passwort, auch wenn du Hublot schließt.
- **Du gibst sie lieber selbst ein**: Klicke auf **Ich gebe sie selbst ein**. Die Erinnerung verschwindet. Du kannst es dir unter **Einstellungen › Passwörter** jederzeit anders überlegen.
- **„Diese Datei scheint vollständig verschlüsselt zu sein“**: Sie wurde wahrscheinlich mit einem Hauptschlüssel exportiert, und nur RDM kann sie öffnen. Wiederhole Schritt 1 ohne Häkchen bei **Mit dem Hauptschlüssel verschlüsseln** und klicke dann auf **Andere Datei wählen**.
- **„Dieser Export wurde ohne die Anmeldedaten erstellt“**: Du kannst fortfahren, Schritt 3 fragt RDM nach den Passwörtern.
- **„Ohne in RDM gefundenes Passwort“**: Kein RDM-Eintrag mit diesem Namen hat ein lesbares Passwort. Bearbeite den Eintrag und gib es ein.
- **Dasselbe Konto wird überall verwendet**: Mit einem [gemeinsamen Konto](clients.md) musst du es nicht Eintrag für Eintrag neu eingeben. Die davon abgedeckten Einträge fallen aus der Erinnerung heraus.

## Umstieg von mRemoteNG

Importiere direkt `confCons.xml` aus `%APPDATA%\mRemoteNG` (oder bei der portablen Version neben dem Programm). Hublot ändert diese Datei nicht.

| In mRemoteNG | In Hublot |
|---|---|
| RDP | RDP, mit Gateway und Bildschirmeinstellungen |
| SSH1, SSH2 | SSH |
| VNC, ARD | VNC |
| HTTP, HTTPS | Web |
| PowerShell | PowerShell |
| Telnet | Telnet |
| Rlogin, RAW, externes Programm | Nicht übernommen, aufgelistet |

- **Die Passwörter werden nicht übernommen**: mRemoteNG verschlüsselt sie, und Hublot kann sie nicht lesen. Die Vorschau sagt, wie viele es sind. Mit einem [gemeinsamen Konto](clients.md) musst du sie nicht einzeln neu eingeben.
- **Nicht übernommene Einstellungen** listet auf, was Hublot nicht hat, etwa die MAC-Adresse oder die PuTTY-Sitzung, mit der Zahl der betroffenen Verbindungen.
- Die Vererbung der Ordner wird angewendet: Jeder Eintrag erhält den geerbten Wert.
- Eine **vollständig** verschlüsselte Datei wird abgelehnt. Schalte diese Option in mRemoteNG aus, speichere, importiere und schalte sie dann wieder ein.

## Umstieg von KeePass

Hublot liest eine `.kdbx`-Datenbank direkt, ohne Umweg über einen Klartext-Export.

![Das Öffnen einer KeePass-Datenbank](../img/de/keepass.png)

1. **Menü › Verbindungen importieren…**, dann wähle deine Datenbank.
2. Gib ihr Passwort ein und wähle, falls sie eine hat, ihre Schlüsseldatei. Hublot nutzt beides einmal und speichert es nicht.
3. Prüfe die Vorschau und importiere dann. Die Passwörter kommen in deinen Tresor.

- Der Typ ergibt sich aus der Adresse: `rdp://`, `ssh://`, `https://`… Fehlt die Angabe, wähle ihn unter **Typ festlegen**.
- Aus den Gruppen werden Ordner.
- Papierkorb, Verlauf, Dateianhänge und benutzerdefinierte Felder werden nicht übernommen. Die Vorschau zählt sie.
- Eine in KeePass geschützte Notiz wird ebenfalls nicht übernommen: Die Notizen von Hublot liegen nicht im Tresor. Behalte sie in KeePass.
- Ein Passwort, das auf einen anderen Eintrag verweist (`{REF:…}`), bleibt leer.
- Unterstützte Formate: KDBX 3 und 4. Eine Datenbank, die mit einem YubiKey geschützt oder mit Twofish verschlüsselt ist, lässt sich nicht öffnen.
- Das Öffnen kann bis zu einer Minute dauern, wenn die Datenbank absichtlich langsam eingestellt ist.

## Das Notizbuch exportieren

**Menü › Notizbuch exportieren (JSON)…** schreibt alle Einträge, ohne jedes Passwort.
