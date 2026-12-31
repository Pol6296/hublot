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

## Hinter einem anderen Server

Wähle unter **Verbinden über** einen SSH-Server: Die Seite öffnet sich wie von diesem Server aus, siehe [SSH](ssh.md). Sie hat ein eigenes Profil in `webview/via-…`: Du musst dich dort einmal neu anmelden.

## iLO und iDRAC

Diese beiden Typen öffnen die Seite einer Verwaltungskarte von HPE oder Dell. Auf Formulare, die verspätet oder in einem Frame erscheinen, wird 20 Sekunden lang gewartet.

## Den Browser wählen

Im Eintrag bietet **Browser** die Auswahl Hublot, Windows-Standard, Chrome, Edge oder Firefox. Außerhalb von Hublot ist das Ausfüllen nicht möglich: Das Passwort wird für 30 Sekunden kopiert, damit du es einfügst.
