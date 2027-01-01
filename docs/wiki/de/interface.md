# Oberfläche

## Das Fenster

- **Oben**: die Suche (Strg+K), **+ Neu**, die Netzwerktools, das Design, das Schloss des Tresors und das Menü.
- **Links**: die Favoriten und die zuletzt verwendeten Verbindungen, darunter der Baum der Verbindungen. Der Tab **Tools** daneben öffnet die [Netzwerktools](outils.md). Strg+B oder die Schaltfläche rechts neben dem Namen Hublot blendet sie aus und wieder ein.
- **In der Mitte**: die Tabs, in denen sich Einträge, Sitzungen und Werkzeuge öffnen.
- **Unten**: eine Warnung, wenn eine [Sicherung](sauvegardes.md) Probleme macht, die Version und die Suche nach [Updates](securite.md), die Zahl der Verbindungen, der Zustand des Tresors, dann Prozessor, Arbeitsspeicher, Systemlaufwerk und Netzwerkdurchsatz des PCs.

## Suchen und starten: die Befehlspalette

Strg+K öffnet die Palette. Tippe ein paar Buchstaben in der richtigen Reihenfolge, auf Akzente kommt es nicht an: `srvad` findet `SRV-AD01`. Gesucht wird in Name, Adresse, Ordner, Benutzer und Tags.

![Die Palette mit Strg+K](../img/de/palette.png)

- **Eingabe** verbindet, **Strg+Eingabe** öffnet den Eintrag.
- **Filter**, in der Palette und im Baum:

| Filter | Findet |
|---|---|
| `client:acme` | Die Einträge eines Ordners |
| `type:ssh` | Einen Typ: rdp, ssh, web, vnc, proxmox, vcenter, veeam… |
| `name:srv` `host:10.0` `account:admin` `tag:prod` | Ein bestimmtes Feld |
| `state:down` | up, down, unknown, favorite, maintenance, retired, locked |

`client:acme type:ssh pare` kombiniert zwei Filter und eine Suche. Derselbe Filter zweimal bedeutet „oder“. Setze den Wert in Anführungszeichen, wenn er ein Leerzeichen enthält: `client:"acme lyon"`. Die französischen Namen funktionieren auch: `nom:`, `hote:`, `compte:`, `etat:injoignable`.
- Die Aktionen findest du dort ebenfalls: Tippe „Scanner“, „Protokoll“, „Design“ oder „Wiki“.
- Das Menü ≡ oben rechts öffnet auch dieses Wiki und direkt darunter die **Versionshinweise**: was jede Version geändert hat, seit der ersten.

## Drei Darstellungen der linken Spalte

**Einstellungen › Darstellung › Linke Spalte**. Die Wahl gilt sofort und bleibt beim nächsten Start erhalten.

![Die drei Darstellungen: Klassisch, Kompakt und Komfort](../img/de/colonnes.png)

| Darstellung | Wofür |
|---|---|
| Klassisch | Eine Zeile pro Eintrag. Die Kundenordner heben sich ab, Linien verbinden ihre Unterordner. Das ist die Voreinstellung |
| Kompakt | Möglichst viele Einträge auf dem Bildschirm: enge Zeilen, Zahl der Einträge neben dem Namen, Ordner ohne Symbol |
| Komfort | Zwei Zeilen pro Eintrag, mit Typ und Adresse, und eine Schaltfläche zum Verbinden auf der gewählten oder überfahrenen Zeile |

Favoriten, Ordner, Suche, Rechtsklick und Tastenkürzel sind überall gleich.

## Erkennen, was offen ist

| Zeichen | Bedeutung |
|---|---|
| Kleines leeres Fenster | Der Eintrag ist in einem Tab geöffnet |
| Kleines gefülltes Fenster und Balken links | Das ist der gerade angezeigte Tab |
| Eine Zahl daneben | Die Zahl der Tabs, die zu diesem Eintrag offen sind |
| Farbiger Hintergrund | Der ausgewählte Eintrag |
| Umrandung | Die Zeile, die den Tastaturfokus hat |

Ein eingeklappter Ordner zeigt ebenfalls an, ob einer seiner Einträge offen ist. Lass die Maus auf einer Zeile ruhen, um den vollständigen Namen, den Ordner und den Status zu lesen.

> „In einem Tab geöffnet“ heißt nicht „verbunden“: Der Tab kann den Eintrag zeigen oder eine getrennte Sitzung. Der Punkt und das Kreuz des [Live-Status](clients.md) betreffen den Server, nicht deine Tabs.

## Der Baum

- **Ein Klick** zeigt den Eintrag, **ein Doppelklick** verbindet. **Strg+Klick** oder ein Klick mit dem Mausrad öffnet einen weiteren Tab.
- **Ziehe einen Eintrag, einen Ordner oder eine Gruppe**: Eine Linie zeigt, wo er landet, über oder unter einer Zeile. Mitten auf einem Ordner losgelassen, wandert er hinein. Ein Eintrag, der auf einer Startgruppe losgelassen wird, kommt zu ihr hinzu. In der Nähe eines Rands scrollt die Liste.
- **Ohne Maus**: Alt+↑ und Alt+↓, oder **Nach oben** und **Nach unten** im Rechtsklickmenü. **Inhalt nach Namen sortieren**, per Rechtsklick auf einen von Hand sortierten Ordner, stellt die automatische Reihenfolge wieder her.
- **Mehrere Einträge gleichzeitig**: Klicke den ersten an, dann den letzten mit **Umschalt**. **Strg+Umschalt+Klick** fügt einen einzelnen Eintrag hinzu oder entfernt ihn. Ziehe sie zusammen, oder öffne sie per Rechtsklick, [bearbeite sie gemeinsam](fiches.md), verschiebe sie, füge sie einer Gruppe hinzu oder lösche sie. Esc hebt die Auswahl auf.
- Das Feld **Filtern** behält nur die passenden Einträge. Die beiden Pfeile klappen alles auf oder zu.
- **Rechtsklick auf einen Eintrag**: verbinden, extern öffnen, bearbeiten, umbenennen, duplizieren, Favoriten, Host oder Passwort kopieren, [Diagnose](diagnostic.md), als .rdp exportieren, zu einer Gruppe hinzufügen, verschieben, löschen.
- **Rechtsklick auf einen Ordner**: neue Verbindung, neuer Unterordner, neue Startgruppe, Ordnereinstellungen, umbenennen, Symbol und Farbe, nach oben oder unten, löschen.
- **Rechtsklick ins Leere**: neue Verbindung oder neuer Ordner, auch wenn das Notizbuch leer ist.
- **Löschen rückgängig machen**: über die Benachrichtigung, mit Strg+Z oder per Rechtsklick ins Leere. Einträge, Gruppen, Einstellungen und Passwörter kehren an ihren Platz zurück, bis zum nächsten Löschen oder bis Hublot geschlossen wird.

> **Ordner samt Inhalt löschen…** entfernt auch seine Unterordner, seine Einträge und deren gespeicherte Passwörter. Hublot zeigt zuerst die Liste und warnt, wenn ein Eintrag als SSH-Sprunghost dient oder eine Sitzung offen ist. Strg+Z macht es rückgängig, bis zum nächsten Löschen oder bis Hublot geschlossen wird; danach bringt dich nur eine [Sicherung](sauvegardes.md) zurück.

Solange ein Filter aktiv ist, lässt sich die Reihenfolge nicht ändern: Ein Teil der Zeilen ist ausgeblendet.

![Einen Ordner löschen: die Liste dessen, was entfernt wird](../img/de/supprimer-dossier.png)

## Mehrere Sitzungen nebeneinander

Ziehe einen Tab an einen Rand des mittleren Bereichs: Es entsteht eine neue Zone. Zonen lassen sich verschachteln, ihre Trennlinien verschiebst du mit der Maus. Jede Zone hat ihren eigenen Tastaturfokus.

Die Bereiche links lassen sich genauso verschieben. Schließt du einen Bereich, wird er ausgeblendet; **Menü › Layout** blendet ihn wieder ein. Das Layout wird in `layout.json` gespeichert und beim Start wiederhergestellt. Eine Sitzung kommt als Eintrag zurück: Nichts verbindet sich von selbst.

Den Tab einer verbundenen Sitzung (RDP, SSH, VNC, PowerShell) oder Hublot mit offenen Sitzungen zu schließen, verlangt eine Bestätigung. Sie lässt sich unter **Einstellungen › Verbindungen › Sitzungen** abschalten.

**Menü › Layout › Layout zurücksetzen** bringt alles wieder an seinen ursprünglichen Platz.

## Diskreter Modus

Das durchgestrichene Auge oben rechts überdeckt Kunden- und Servernamen, IP-Adressen, Domänen und Kontakte mit einem Balken, zum Beispiel beim Teilen des Bildschirms. Ein zweiter Klick zeigt sie wieder. Beim Start von Hublot ist er immer aus.

![Der diskrete Modus](../img/de/discret.png)

> Ein RDP- oder VNC-Desktop und eine Webseite bleiben sichtbar, ebenso ein Name, der nicht in deinem Notizbuch steht. Ein Ordner mit einem gängigen Namen, etwa „Kunde“ oder „Server“, wird nicht überdeckt. Prüfe den Bildschirm, bevor du ihn teilst.

## Prozessortemperatur

Viele PCs liefern sie ohne Administratorrechte nicht. Hublot zeigt dann die des Grafikchips an und weist beim Überfahren mit der Maus darauf hin.
