# Hublot starten

Hublot ordnet deine Remoteverbindungen in einem Baum und öffnet sie in Tabs. Es ist eine einzige Datei, `hublot.exe`, für Windows 10 und 11: nichts zu installieren, keine Administratorrechte.

![Hublot: links der Baum, rechts der Eintrag eines Servers, unten der Zustand des PCs](../img/de/accueil.png)

## Erster Start

1. Lege `hublot.exe` in einen Ordner, in den du schreiben darfst. Hublot legt dort seine Dateien an.
2. Starte es und wähle deine Sprache unter den acht angebotenen. Danach stellt eine Seite die Software vor, und ein Assistent bietet an, deine Verbindungen aus Remote Desktop Manager zu übernehmen (siehe [Umstieg von RDM](import.md)).
3. Erstelle deinen ersten Eintrag mit **+ Neu** oder Strg+N, gib ihm einen Namen und eine Adresse, dann **Speichern**.
4. Doppelklicke im Baum auf den Eintrag: Die Sitzung öffnet sich in einem Tab.

![Die Willkommensseite beim ersten Start](../img/de/bienvenue.png)

## Begriffe, die du kennen solltest

| Begriff | Was es ist |
|---|---|
| Eintrag | Eine Verbindung: Name, Adresse, Typ und ihre Einstellungen |
| Notizbuch | Alle deine Einträge, in `data.json` |
| Tresor | Deine verschlüsselten Passwörter, in `vault.bin` |
| Sitzung | Eine offene Verbindung, in einem Tab |
| Ordner | Meistens ein Kunde. `Clients/Acme` erzeugt zwei Ebenen |
| Gemeinsames Konto | Ein Benutzer und ein Passwort für mehrere Einträge |

## Auf dem neuesten Stand bleiben

Hublot meldet sich unten links, wenn eine neue Version erschienen ist, und installiert sie, wenn du es möchtest. Die Details stehen unter [Dateien und Sicherheit](securite.md).

## Hublot mitnehmen

Kopiere den ganzen Ordner auf einen USB-Stick oder einen anderen PC. Der Tresor lässt sich überall mit deinem Masterpasswort öffnen. Die Details zu jeder Datei stehen unter [Dateien und Sicherheit](securite.md).

> Öffne denselben Ordner möglichst nicht von zwei PCs gleichzeitig: Wer zuletzt speichert, gewinnt.
