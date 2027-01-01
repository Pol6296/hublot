# Diagnose einer Verbindung

Wenn ein Eintrag keine Verbindung herstellt, sucht **Diagnose**, woran es hakt. Die Schaltfläche befindet sich auf dem Eintrag, im Rechtsklickmenü des Baums und über einer fehlgeschlagenen Sitzung (**Ursache suchen**).

![Die Diagnose eines Eintrags](../img/de/diagnostic.png)

| Schritt | Was geprüft wird |
|---|---|
| Name (DNS) | Der Name liefert eine Adresse |
| Netzwerk | Die Maschine antwortet auf den Ping |
| Port | Der Port nimmt eine Verbindung an, lehnt sie ab oder antwortet nicht |
| Dienst | RDP, SSH und VNC: Es antwortet wirklich der richtige Dienst |
| Zertifikat | Webseiten und Hypervisoren: von Windows anerkannt, akzeptiert oder geändert |
| Serverschlüssel | SSH: bekannt, unbekannt oder geändert |
| Authentifizierung | Ein Passwort ist bereit, fehlt oder liegt in einem gesperrten Tresor |

Jeder Schritt sagt, was **festgestellt** wurde. Vermutet Hublot eine Ursache, schreibt es „wahrscheinlich“ und schlägt vor, was du prüfen kannst.

- **Stoppen** bricht die Suche ab. Das bereits Festgestellte bleibt angezeigt.
- Bei einem [OpenVPN](openvpn.md)-Eintrag sind die Schritte der Client, das Profil und dann der aus dem Protokoll gelesene Status.
- **Es wird kein Passwort gesendet.** Ein weiterer Versuch könnte das Konto sperren. Eine abgelehnte Anmeldung stammt also vom letzten Verbindungsversuch, nicht von der Diagnose.
- Hinter einem SSH-Sprunghost oder einem RDP-Gateway wird nur dieser erste Server geprüft. Die Zielmaschine ist von hier aus nicht sichtbar.
- Ein Ping ohne Antwort beweist nichts: Viele Firewalls blockieren ihn.
- **Route verfolgen** zeigt, über welche Router die Verbindung läuft, siehe [Netzwerktools](outils.md).
- **Ergebnis kopieren** liefert einen Text ohne Passwort, mit den vorgeschlagenen Maßnahmen, zum Einfügen in ein Ticket. Er enthält den Namen und die Adresse des Servers.
