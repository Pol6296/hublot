# Webseiten, iLO und iDRAC

## Webseite

Die Seite öffnet sich in einem Tab, mit WebView2, der von Windows mitgelieferten Edge-Engine. Mit den Schaltflächen kannst du zurückgehen, neu laden, die Anmeldedaten ausfüllen oder die Seite im Browser öffnen.

Cookies und Cache liegen in `webview/` neben `hublot.exe`. Eine Web-Sitzung bleibt daher von einem Mal zum nächsten offen.

## Automatisches Ausfüllen

Hublot füllt die Seite mit dem verknüpften [Bitwarden](bitwarden.md)-Element aus, sonst mit dem Passwort des Eintrags. Das tut es nur, wenn:

- die Seite die Adresse des Eintrags hat: gleiches Protokoll, gleicher Host, gleicher Port. Der Wechsel von `http` zu `https` auf demselben Host wird akzeptiert;
- die Felder leer sind;
- es eine Anmeldeseite ist, mit nur einem Passwortfeld.

Hublot füllt aus, aber du bestätigst selbst, außer bei einem [NAS](nas.md), wo es die Anmeldung bis zum Ende durchführt. Die Schaltfläche **Ausfüllen** wiederholt den Vorgang.

## Dies ist keine sichere Verbindung

Diese Warnung erscheint, wenn Windows das Zertifikat der Website nicht anerkennt. Das ist bei iLO, iDRAC, Routern und Druckern mit selbstsigniertem Zertifikat üblich.

Damit du sie nicht mehr siehst, öffne den Eintrag mit **Bearbeiten** und hake **Zertifikat › Ohne die Warnung „Dies ist keine sichere Verbindung“ öffnen** an. Die Option ist anfangs ausgeschaltet und wird für jeden Eintrag einzeln festgelegt.

- Hublot liest bei jedem Öffnen das Zertifikat der Website und akzeptiert dann nur dieses. Eine andere Website mit ungültigem Zertifikat bleibt blockiert.
- Die Seite hat ein eigenes Profil in `webview/cert-…`: Du musst dich dort einmal neu anmelden.
- Ein externer Browser behält seine Warnung.

> Die Identität der Website wird nicht mehr geprüft: Wer das Netzwerk umleitet, könnte das ausgefüllte Passwort empfangen. Nutze die Option nur in einem vertrauenswürdigen Netzwerk oder VPN.

## Ablauf des Zertifikats

Hublot warnt dich, wenn das Zertifikat einer `https`-Seite in weniger als 30 Tagen abläuft oder abgelaufen ist: höchstens einmal am Tag. Das Datum steht auch im Eintrag und im [Dashboard](tableau.md).

- Es wird gelesen, wenn die Seite in einem Tab geöffnet wird, und einmal am Tag für die Einträge, die auf den [Live-Status](clients.md) antworten.
- Die Verbindung wird getrennt, sobald das Zertifikat da ist: Es wird keine Seite angefordert und es werden keine Zugangsdaten gesendet.
- Eine Seite, die hinter einem SSH-Server geöffnet wird, wird nicht überwacht.

## Hinter einem anderen Server

Wähle unter **Verbinden über** einen SSH-Server: Die Seite öffnet sich wie von diesem Server aus, siehe [SSH](ssh.md). Sie hat ein eigenes Profil in `webview/via-…`: Du musst dich dort einmal neu anmelden.

## iLO und iDRAC

Diese beiden Typen öffnen die Seite einer Verwaltungskarte von HPE oder Dell. Auf Formulare, die verspätet oder in einem Frame erscheinen, wird 20 Sekunden lang gewartet.

## Zustand des Servers

![Der Zustand eines Servers, über seine iLO-Karte ausgelesen](../img/de/sante.png)

**Zustand**, im Eintrag oder per Rechtsklick, liest den Zustand des Servers aus der Karte: Laufwerke, RAID, Netzteile, Lüfter, Temperaturen und Speicher, mit Modell, Seriennummer und Firmware. Probleme stehen immer oben.

- Abgerufen wird, **wenn du es verlangst**, nie von selbst. **Erneut abrufen** aktualisiert. Das [Dashboard](tableau.md) behält das letzte Ergebnis.
- Hublot liest nur: Es ändert nichts und schließt am Ende seine Sitzung auf der Karte.
- „Keine Angabe“ heißt, dass die Karte dazu nichts geliefert hat. Das ist kein Defekt.
- Beim ersten Mal zeigt Hublot den Fingerabdruck des Zertifikats und sendet nichts ohne deine Zustimmung.
- Ein abgelehntes Passwort wird nie von selbst erneut gesendet.
- Nötig ist die **Redfish**-Schnittstelle über HTTPS: iLO 4, 5 oder 6, iDRAC 8 oder 9. Eine iLO 3 oder eine alte iDRAC 7 hat sie nicht.

> Nur an **simulierten** Karten getestet, siehe [Was geprüft wurde](fiabilite.md).

## Den Browser wählen

Im Eintrag bietet **Browser** die Auswahl Hublot, Windows-Standard, Chrome, Edge oder Firefox. Außerhalb von Hublot ist das Ausfüllen nicht möglich: Das Passwort wird für 30 Sekunden kopiert, damit du es einfügst.
