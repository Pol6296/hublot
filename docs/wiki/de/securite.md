# Dateien und Sicherheit

## Die Dateien von Hublot

Alles liegt neben `hublot.exe`.

| Datei | Inhalt | Verschlüsselt |
|---|---|---|
| `data.json` | Einträge, Ordner, Gruppen, Einstellungen | Wahlweise |
| `vault.bin` | Passwörter | Ja |
| `hello.bin` | Schlüssel des Tresors, falls [Windows Hello](coffre.md) aktiviert ist | Ja |
| `journal.jsonl` | Verbindungsprotokoll | Wahlweise |
| `hublot.log`, `hublot-ancien.log` | Technisches Protokoll | Nein |
| `scans.json` | Gespeicherte Netzwerkscans | Wahlweise |
| `releves.json` | Zuletzt gelesene Stände für das [Dashboard](tableau.md) | Wahlweise |
| `layout.json` | Layout des Fensters | Wahlweise |
| `langue.txt` | Gewählte Sprache | Nein |
| `icons/` | Importierte Bilder | Nein |
| `webview/` | Cookies und Cache der Webseiten | Durch Windows, teilweise |
| `veille.json` | Wiederherzustellende Windows-Energieeinstellungen | Nein |
| `avant-restauration/` | Kopien vor einer Wiederherstellung oder Verschlüsselung | Tresor, und Notizbuch, falls es verschlüsselt war |
| `data.json.vN.bak` | Kopie vor einer Formatumwandlung | Nein |

> Ohne verschlüsseltes Notizbuch sind Servernamen, Konten und SSH-Befehle für jeden lesbar, der diesen Ordner öffnet. Schreibe nie ein Passwort in einen Befehl oder eine Notiz, und schütze den Datenträger mit BitLocker.

## Das Notizbuch verschlüsseln

**Einstellungen › Passwörter › Schutz des Notizbuchs › Notizbuch verschlüsseln…** Freiwillig und umkehrbar.

![Die Bestätigung vor dem Verschlüsseln](../img/de/chiffrer.png)

- Die in der Tabelle mit „Wahlweise“ markierten Dateien werden wie der Tresor mit XChaCha20-Poly1305 verschlüsselt. Ihr Schlüssel wird zufällig erzeugt und **im Tresor** abgelegt.
- Hublot fragt bei jedem Start nach dem Masterpasswort. Vorher wird nichts angezeigt.
- Unmittelbar davor wird eine geprüfte Kopie des Notizbuchs in `avant-restauration/` angelegt. Sie ist unverschlüsselt: Lösche sie über dieselbe Einstellung, sobald du sicher bist.
- Hublot meldet noch unverschlüsselte Kopien neben der exe und in deinen Sicherungsordnern. **Ohne dich löscht es nichts.**

Die Grenzen, die du kennen solltest:

- **Masterpasswort vergessen oder `vault.bin` verloren: Auch das Notizbuch ist verloren.** Behalte eine geplante Sicherung, sie enthält beides.
- Das technische Protokoll, die Profile der Webseiten, deine alten Sicherungen und die von dir exportierten Dateien (.rdp, CSV) bleiben lesbar.
- Das Löschen einer unverschlüsselten Kopie ist ein gewöhnliches Löschen: Ein Wiederherstellungswerkzeug kann noch Teile davon auf dem Datenträger finden. BitLocker schützt besser.
- Das Sperren des Tresors verbirgt ein bereits auf dem Bildschirm geöffnetes Notizbuch nicht.
- Die Optimierung „Leistungsstärkste Grafikkarte verwenden“ wird nicht angewendet: Diese Einstellung wird vor dem Öffnen des Notizbuchs gelesen.
- Eine Hublot-Version, die älter als 0.15 ist, kann ein verschlüsseltes Notizbuch nicht lesen. Wähle zuerst **Wieder entschlüsseln…**.

## Windows Hello: was sich ändert

Ohne die Option öffnet nur das Masterpasswort den Tresor. Mit ihr gibt es einen **zweiten Weg hinein**: Wer deine Windows-PIN kennt und deine Sitzung benutzt, kann den Tresor öffnen.

- `hello.bin` enthält den Schlüssel des Tresors, verschlüsselt. Um ihn zu lesen, braucht es eine Signatur, die Windows erst nach deinem Fingerabdruck, deinem Gesicht oder deiner PIN liefert. Der Schlüssel von Windows verlässt den PC nicht.
- Das Masterpasswort wird nirgends gespeichert, auch nicht verschlüsselt. `vault.bin` ändert sich nicht.
- `hello.bin` ist in keiner Sicherung enthalten. Auf einen anderen PC kopiert, ist die Datei nutzlos.
- Eine kurze PIN schützt schlechter als ein langes Masterpasswort. Auch ein Schadprogramm, das in deiner Sitzung läuft, kann eine Windows-Hello-Abfrage anzeigen: Bestätige nur die, die du gerade selbst ausgelöst hast.

## Was Hublot im Netzwerk tut

Es kontaktiert nur die Maschinen deiner Einträge, die, die du in den Netzwerktools angibst, das VPN eines Ordners und, wenn du es nutzt, Bitwarden über `bw`. Bei jedem Start fragt es außerdem GitHub nach der Nummer der neuesten Version, ohne etwas aus deinem Notizbuch oder von deinem PC zu senden. Es sendet keine Statistiken und installiert nichts ohne deine Zustimmung.

Der [Live-Status](clients.md) ist anfangs ausgeschaltet. Ist er aktiviert, prüft er alle 30 Sekunden den Port der Einträge des Ordners.

## Die Prüfungen

- **SSH**: Fingerabdruck wird vor dem Passwort gezeigt; ein geänderter Schlüssel wird abgelehnt.
- **SSH-Sprunghost**: Schlüssel jedes Servers wird geprüft; Tunnel nur auf diesem PC offen, solange der Tab offen ist; nie ersatzweise eine direkte Verbindung.
- **Proxmox und vCenter**: ein unbekanntes Zertifikat wird vor jedem Senden gezeigt; ein geändertes Zertifikat wird gemeldet.
- **Web**: Anmeldedaten werden nur an der Adresse des Eintrags ausgefüllt; ein unbekanntes Zertifikat wird gemeldet, außer du hast es im [Eintrag](web.md) akzeptiert.
- **OpenVPN**: Hublot gibt OpenVPN GUI den Namen des Profils, nie Anmeldedaten, und liest dessen Protokoll, um den Status zu kennen. Siehe [OpenVPN](openvpn.md).
- **Externe Programme**: Host, Benutzer und Domäne werden geprüft und dann ohne Shell übergeben. Ein importierter Eintrag kann keinen Befehl einschleusen.

## Hublot aktualisieren

Wird eine neuere Version veröffentlicht, meldet Hublot das, und unten links neben der Versionsnummer erscheint **Version … installieren** („… installieren“ in einem schmalen Fenster). Klicke darauf, um die Neuerungen zu lesen, dann **Installieren** oder **Später**. Selbst suchen: das Symbol an derselben Stelle oder „Update“ in der Palette mit Strg+K.

![Die neue Version, ihre Hinweise und die Schaltfläche Installieren](../img/de/mise-a-jour.png)

1. Hublot lädt `hublot.exe` unter dem Namen `hublot.exe.nouveau` in seinen Ordner herunter.
2. Es prüft Größe und SHA-256-Prüfsumme, die GitHub mit der Version veröffentlicht. Eine abweichende Datei wird gelöscht und nie ausgeführt.
3. Sie tritt an die Stelle der alten exe. **Jetzt neu starten** schließt Hublot und öffnet die neue Version. Du kannst auch warten: Bis zum Neustart ändert sich nichts.

Schlägt ein Schritt fehl, bleibt die vorhandene Version in Betrieb. Vorabversionen werden nie angeboten.

> Diese Prüfsumme beweist, dass die Datei die auf GitHub veröffentlichte ist, und nicht mehr: Die exe ist nicht signiert. Vor einem gestohlenen GitHub-Konto würde sie nicht schützen.

## Zu einer früheren Version zurückkehren

Eine neue Version kann das Notizbuch umwandeln. Sie behält das alte als `data.json.vN.bak`. Um von 0.19.0 zu 0.18.2 zurückzukehren: Schließe Hublot, lege `data.json` beiseite, benenne `data.json.v18.bak` in `data.json` um und setze dann die exe der 0.18.2 wieder ein, die du unter den auf GitHub veröffentlichten Versionen findest. Du erhältst das Notizbuch von vor dem Update zurück; `vault.bin` ändert sich nicht. Eine zu alte Version weigert sich, ein neueres Notizbuch zu speichern, um es nicht zu beschädigen.
