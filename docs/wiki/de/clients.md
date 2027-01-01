# Kunden und Ordner

Drei Funktionen ersparen dir, dieselben Einstellungen für jeden Server eines Kunden zu wiederholen.

## Gemeinsame Konten

Ein gemeinsames Konto enthält einen Benutzer, eine Domäne und ein Passwort. Alle Einträge, die es nutzen, folgen ihm: Du änderst das Passwort an nur einer Stelle.

- Lege es unter **Einstellungen › Passwörter › Gemeinsame Konten** an, oder aus einem Eintrag heraus mit **Neues gemeinsames Konto…**.
- Löschst du es, wird auch sein Passwort gelöscht. Seine Einträge verwenden wieder ihr eigenes oder fragen erneut danach.

## Doppelte Konten bündeln

**Einstellungen › Passwörter › Doppelte Konten bündeln…** sucht innerhalb desselben Kunden die Einträge, die sich mit demselben Konto anmelden. Ein Kunde ist ein Ordner der ersten Ebene.

![Die doppelten Konten, die gebündelt werden können](../img/de/regrouper.png)

- Nichts ist im Voraus angehakt: Du wählst jede Bündelung und den Namen des Kontos.
- Ein Eintrag ohne gespeichertes Passwort wird nicht verglichen. Mit Bitwarden verknüpfte oder aus einer .rdp-Datei importierte Einträge bleiben außen vor.
- Jeder Eintrag behält seinen alten Benutzer und sein altes Passwort. Lösche das gemeinsame Konto, um zurückzukehren.

## Ordnereinstellungen

Rechtsklick auf einen Ordner, **Ordnereinstellungen…**. Das gewählte Konto, die Domäne und die RDP-Optionen gelten für seine Einträge und Unterordner.

![Die Einstellungen eines Kundenordners](../img/de/dossier.png)

Hublot ergänzt einen Eintrag in dieser Reihenfolge:

1. Was der Eintrag selbst angibt.
2. Der nächstgelegene Ordner.
3. Die Ordner darüber, bis zur Wurzel.

- Das **Konto** des Ordners gilt für RDP-, SSH- und PowerShell-Einträge, die weder Benutzer noch Passwort haben.
- Eine **RDP-Option** folgt dem Ordner, solange sie im Eintrag ihren Ausgangswert behält.
- Entferne in einem Eintrag den Haken bei **Mit den Ordnereinstellungen ergänzen**, um ihn auszunehmen.

## VPN des Kunden

Wähle in **Ordnereinstellungen…** das VPN des Kunden. Hublot baut es auf, bevor es einen Eintrag des Ordners öffnet, und wartet dann höchstens 45 Sekunden. **Abbrechen** bricht alles ab.

| Auswahl | Was anzugeben ist |
|---|---|
| Windows-VPN | Die Verbindung, aus der Liste gewählt. Verbinde sie einmal aus Windows heraus und lass das Passwort speichern |
| Anderes Programm | Der Befehl zum Verbinden und der zum Trennen von Sophos, FortiClient, OpenVPN… |

- Hublot trennt das VPN 5 Sekunden, nachdem der letzte Tab des Kunden geschlossen wurde, **aber nur, wenn es das VPN selbst aufgebaut hat**.
- Bei einem anderen Programm gilt das VPN als aufgebaut, sobald der Server des Eintrags antwortet. Hinter einem RDP-Gateway ist das der Fall, wenn der Befehl ohne Fehler endet.
- Antwortet der Server schon vor dem Start, startet Hublot das andere Programm nicht und sagt dir das. Prüfe dann, ob du im richtigen Netzwerk bist: Zwei Kunden können dieselben Adressen haben.
- Bei RDP in einem Tab warnt dich Windows, wenn es die Identität des Servers nicht prüfen kann. Die Stufe lässt sich im Eintrag ändern.
- Ein Befehl, der ein Passwort aus dem Tresor enthält, wird abgelehnt: Andere Programme könnten es mitlesen.
- Ein externes Programm, dessen Ende Hublot nicht sieht, etwa PuTTY, hält das VPN offen, bis der PC heruntergefahren oder das VPN selbst getrennt wird.

## Live-Status

Setze in den Ordnereinstellungen den Haken bei **Anzeigen, ob die Server antworten**. Hublot prüft dann alle 30 Sekunden den Port jedes Eintrags.

| Zeichen | Bedeutung |
|---|---|
| Gefüllter Punkt | Der Port antwortet |
| Kreuz | Der Port antwortet nicht |
| Leerer Ring | Unbekannt: noch nicht geprüft, Ergebnis zu alt oder Server hinter einem RDP-Gateway oder SSH-Sprunghost |

- Bei minimiertem Fenster wird nichts geprüft. Höchstens 16 Prüfungen starten gleichzeitig.
- Jede Prüfung öffnet eine Verbindung und schließt sie wieder: Manche Server schreiben das in ihr Protokoll.
- Ein antwortender Port beweist nicht, dass der Dienst funktioniert.

## Kundenseite

Rechtsklick auf einen Ordner, **Kundenseite…**: die Kontakte, die Vertragsnummer und die Hinweise, die vor jeder Arbeit zu lesen sind. Alles wird beim Tippen mit dem Ordner gespeichert. Danach zeigt jeder Eintrag des Ordners einen Link zu dieser Seite.

![Die Seite eines Kunden](../img/de/client.png)

> Schreibe dort kein Passwort hinein: Das Notizbuch ist nicht der Tresor.

## Inventar

Rechtsklick auf einen Ordner, **Inventar…**: die Liste seiner Verbindungen mit Name, Typ, Adresse, Ordner und Tags auf einer Seite zum Drucken oder Versenden. Sie enthält weder Konto noch Passwort noch Notiz.

## Startgruppen

Eine Gruppe öffnet mehrere Verbindungen auf einmal: zum Beispiel die Desktops, die Webseite und das Terminal eines Einsatzes.

1. Rechtsklick auf den Kundenordner, **Neue Startgruppe…**.
2. Hake die Einträge an. Sie öffnen sich in der Reihenfolge, in der du sie anhakst.
3. Doppelklicke auf die Gruppe, um alles zu starten. Die Palette bietet das ebenfalls an.

![Der Editor einer Startgruppe](../img/de/groupe.png)

Nach dem Tresor wird nur einmal gefragt. Beim Löschen einer Gruppe bleiben ihre Einträge erhalten.
