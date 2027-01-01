# Interface

## The window

- **At the top**: the search (Ctrl+K), **+ New**, the network tools, the theme, the vault padlock and the menu.
- **On the left**: favorites and recent connections, then the connection tree. The **Tools** tab, next to it, opens the [network tools](outils.md). Ctrl+B, or the button to the right of the Hublot name, hides it and brings it back.
- **In the middle**: the tabs, where entries, sessions and tools open.
- **At the bottom**: a warning if a [backup](sauvegardes.md) has a problem, the version and the [update](securite.md) check, the number of connections, the vault state, then the PC's processor, memory, system disk and network throughput.

## Search and launch: the palette

Ctrl+K opens the palette. Type a few letters in order, without worrying about accents: `srvad` finds `SRV-AD01`. The search covers the name, address, folder, user and tags.

![The Ctrl+K palette](../img/en/palette.png)

- **Enter** connects, **Ctrl+Enter** opens the entry.
- **Filters**, in the palette and in the tree:

| Filter | Finds |
|---|---|
| `client:acme` | The entries of a folder |
| `type:ssh` | A type: rdp, ssh, web, vnc, proxmox, vcenter, veeam… |
| `name:srv` `host:10.0` `account:admin` `tag:prod` | A specific field |
| `state:down` | up, down, unknown, favorite, maintenance, retired, locked |

`client:acme type:ssh pare` combines two filters and a search. The same filter written twice means “or”. Use quotes if the value contains a space: `client:"acme lyon"`. The French names work too: `nom:`, `hote:`, `compte:`, `etat:injoignable`.
- Actions are there too: type “scanner”, “log”, “theme” or “wiki”.
- The ≡ menu, at the top right, also opens this wiki and, just below it, the **Release notes**: what each version changed, since the first one.

## Three layouts for the left column

**Settings › Appearance › Left column**. The choice applies immediately and is kept at the next startup.

![The three layouts: Classic, Compact and Comfortable](../img/en/colonnes.png)

| Layout | What for |
|---|---|
| Classic | One line per entry. Client folders stand out, lines link their subfolders. This is the default |
| Compact | The most entries on screen: tight lines, number of entries next to the name, folders without icon |
| Comfortable | Two lines per entry, with the type and address, and a button to connect on the selected or hovered line |

Favorites, folders, search, right-click and shortcuts are the same everywhere.

## Spotting what is open

| Marker | Meaning |
|---|---|
| Small empty window | The entry is open in a tab |
| Small filled window and bar on the left | This is the tab currently displayed |
| A number next to it | The number of tabs open on this entry |
| Colored background | The selected entry |
| Outline | The line that has the keyboard |

A collapsed folder also shows whether one of its entries is open. Hover over a line to read its full name, folder and state.

> “Open in a tab” doesn't mean “connected”: the tab may be showing the entry, or a dropped session. The dot and the cross of the [live status](clients.md) are about the server, not your tabs.

## The tree

- **One click** shows the entry, **a double-click** connects. **Ctrl+click** or a middle-click opens one more tab.
- **Drag an entry, a folder or a group**: a line shows where it will land, above or below a row. Dropped in the middle of a folder, it goes inside. Dropped on a launch group, an entry is added to it. Near an edge, the list scrolls.
- **Without the mouse**: Alt+↑ and Alt+↓, or **Move up** and **Move down** on right-click. **Sort its content by name**, on right-clicking a folder arranged by hand, restores the automatic order.
- **Several entries at once**: click the first, then the last with **Shift**. **Ctrl+Shift+click** adds or removes a single entry. Drag them together, or right-click to open them, [edit them together](fiches.md), move them, add them to a group or delete them. Esc cancels the selection.
- The **Filter** field keeps only the matching entries. The two arrows expand or collapse everything.
- **Right-click an entry**: connect, open externally, edit, rename, duplicate, favorite, copy the host or password, [diagnose](diagnostic.md), export as .rdp, add to a group, move, delete.
- **Right-click a folder**: new connection, new subfolder, new launch group, folder settings, rename, icon and color, move up or down, delete.
- **Right-click in empty space**: new connection or new folder, even when the notebook is empty.
- **Undo a deletion**: from the notification, with Ctrl+Z, or with a right-click on empty space. Entries, groups, settings and passwords go back to their place, until the next deletion or until you close Hublot.

> **Delete folder and its content…** also erases its subfolders, its entries and their saved passwords. Hublot shows the list first, and warns you if an entry is used as an SSH jump host or if a session is open. Ctrl+Z undoes it until the next deletion or until you close Hublot; after that, only a [backup](sauvegardes.md) lets you go back.

While a filter is active, the order can't be changed: some of the lines are hidden.

![Deleting a folder: the list of what will be erased](../img/en/supprimer-dossier.png)

## Several sessions side by side

Drag a tab to an edge of the central area: an area is created. Areas nest, and their dividers can be moved with the mouse. Each area keeps its own keyboard.

The panes on the left move the same way. Closing a pane hides it; **menu › Layout** shows it again. The layout is saved in `layout.json` and restored at startup. A session comes back as an entry: nothing connects on its own.

Closing the tab of a connected session (RDP, SSH, VNC, PowerShell), or Hublot with open sessions, asks for confirmation. You can turn it off in **Settings › Connections › Sessions**.

**Menu › Layout › Reset layout** puts everything back in its original place.

## Discreet mode

The crossed-out eye, at the top right, covers client and server names, IP addresses, domains and contacts with a bar, for example while you share your screen. Click it again to bring them back. It is always off when Hublot starts.

![Discreet mode](../img/en/discret.png)

> An RDP or VNC desktop and a web page stay visible, and so does a name that is not in your notebook. A folder with an everyday name, such as “Client” or “Servers”, is not covered. Check the screen before you share it.

## Processor temperature

Many PCs don't report it without administrator rights. Hublot then shows the graphics chip's temperature, and says so on hover.
