# Release notes

What each version of Hublot added, improved and fixed. The latest is at the top.

> Tried only on simulations: Windows Hello, iLO, iDRAC, Proxmox, vCenter, Hyper-V, Veeam, NAS, Telnet and serial port. See [What was tried](fiabilite.md).

## 0.21.0 · Performance, client pages and room for mistakes

January 1, 2027

- **Server performance** on its entry: processor, memory, disks and network, with the technical details. Windows and Linux, with nothing to install.
- **Client page**: contacts, contract number and instructions, one click away from each entry.
- **Undo a deletion**: with a button or Ctrl+Z, passwords included.
- **Previous passwords**: the last five of each entry stay in the vault, with their date.
- **Client inventory**: the list of its servers, to print or send, with no account or password.
- **Files dragged** from Explorer to an SSH server.
- **Discreet mode**: a button hides client names and addresses while you share your screen.

## 0.20.0 · Easier reading, reports and alerts

January 1, 2027

- **Service report**: one page per client, with dates, durations and servers, to send or print.
- **Certificates**: Hublot warns you before the one of a web page expires.
- **Host outage**: multi-ping sends a Windows notification when a host goes down or comes back, even with Hublot minimized.
- **Text size** can be set, for the interface and for the terminal, and is kept from one start to the next.
- **Left column** hidden or brought back with Ctrl+B.
- **Centered pages**: Settings, Dashboard, Health and Import, like Network tools.

## 0.19.1 · Clearer network tools

January 1, 2027

- **A single menu** in Network tools: the page no longer repeats the one in the left pane.
- **Centered page**: its content adapts to the window width and stays in the middle.

## 0.19.0 · Pick up where you left off, and more hardware

January 1, 2027

- **Session restore**: at startup, Hublot offers to reopen the sessions from last time.
- **Edit several entries** at once, with a preview before and an undo after. Ctrl+E opens the window.
- **Server health**: disks, RAID, power supplies, fans and temperatures, read from the iLO or iDRAC.
- **Hyper-V**: machines, state, snapshots and console, as for Proxmox and vCenter.
- **Telnet and serial port**: a switch console in a tab, with the Break signal.
- **Traceroute**, in Network tools, on each entry and in the diagnosis.
- **KeePass import**: a KDBX 3 or 4 database goes straight into the vault.
- **Windows Hello** opens the vault by fingerprint, face or PIN. Off by default.
- **Old notebook copies**: Hublot offers to clean them up.
- **Release notes**: this page.

## 0.18.2 · Eight languages and network profiles

December 31, 2026

- **Languages**: French, English, German, Spanish, Portuguese, Russian, Japanese and Chinese, wiki included.
- **Network profiles**: a network card's address, gateway and DNS changed in one click, with a way back.
- **Coming from RDM**: three steps on screen. An encrypted export is recognized and explained.
- **Vault**: locks after 180 minutes without activity, set with a slider.
- **Fixed**: a known cause of crashes on closing, related to graphics drivers.

## 0.18.1 · The master password when you want it

December 30, 2026

- **Your choice of delay**: from 5 minutes to 8 hours without activity, or only at launch.
- **Fixed**: an OpenVPN refusal that is slow to arrive is shown, instead of leaving “Connecting”.

## 0.18.0 · See what is open

December 30, 2026

- **Open entries**: a marker in the tree shows the open entries and the one on screen.
- **Three left columns**: Classic, Compact or Comfortable.
- **See a password**: a “Show” button, for 30 seconds, with the vault open.
- **OpenVPN**: an entry opens a client's profile through OpenVPN GUI.
- **Logos** for Aruba, HPE, vCenter, ESXi and Hyper-V, drawn for Hublot.
- **Backups**: a history of attempts, and a reminder to try a restore.
- **Hublot asks** before closing a connected session.
- **Changed**: each password is rated on its own, without flagging those used by several entries.

## 0.17.0 · Hublot updates itself

December 30, 2026

- **Built-in update**: Hublot announces a new version, shows what's new, then downloads, checks and replaces the exe when you click.
- **Check for updates** on demand, next to the version number.
- **Fixed**: a program that stops right after starting no longer leaves its tab open.

## 0.16.0 · The tree, arranged your way

December 30, 2026

- **Arrange the tree**: drag an entry or a folder above, below or inside another, or use Alt+↑ and Alt+↓.
- **Select several entries** with Shift+click, then move, open or delete them together.
- **Delete a whole folder**, after seeing the list of what will go.
- **Automatic logos** based on the entry's type and name: Windows, Proxmox, VMware, Veeam, Synology, Sophos…
- **Fixed**: the icon and color window fits on a small screen.

## 0.15.0 · More reliable

December 30, 2026

- **Checked backups**: Hublot reports a missing, old or damaged backup.
- **Encrypted notebook**, if you want it: names, addresses, accounts and commands.
- **Dashboard** per client: unreachable servers, failed backups, machines that are off.
- **Diagnose** a connection: name, network, port, certificate or SSH key.
- **mRemoteNG import**, with preview and duplicates.
- **Search filters**, by client, type, account or state.
- **Fixed**: pointer that kept changing, keyboard lost when returning to a terminal, entry closed without warning, refused password sent again to Proxmox or vCenter.

## 0.14.0 · Veeam, NAS and a full scanner

December 24, 2026

- **Veeam**: backup jobs, history and space left in the repositories.
- **Synology and QNAP NAS**: username, then password filled in page after page.
- **Tools pane** next to Connections.
- **Network scanner**: several ranges at once, common ports or all 65,535.
- **Right-click the empty space** in the left column: new connection or new folder.
- **Fixed**: the light/dark button returns to your last theme, OLED included.

## 0.13.0 · Clean display and technical log

December 23, 2026

- **Technical log**: actions, connections, drops, errors and crashes, with the time.
- **Fixed**: cut or overlapping texts in about ten screens, entry types impossible to select in a small window, tab opened off screen.

## 0.12.0 · Fewer repeated accounts

December 23, 2026

- **Group accounts**: entries that have the same account can share it.
- **Restore a backup** from the date you choose.
- **SSH jump host**: go through one server to reach those behind it, over SSH, RDP or web.
- **Group input**: the same command sent to several SSH sessions.
- **Fixed**: right-click menu hidden behind an RDP desktop, sleep that started despite the option.

## 0.11.0 · Fewer dead tabs

December 23, 2026

- **The tab closes** when you log off, in RDP and SSH.
- **Automatic reconnection** after a network drop, five attempts at most.
- **Client VPN**: opened before the connection, closed after the last session.
- **Live status**: a dot on each entry says whether the server responds.
- **Compare two network scans**, with CSV export.
- **Vault**: locked together with Windows, with an adjustable delay.
- **Short animations**, which can be turned off.

## 0.10.0 · Hypervisors and wiki

December 23, 2026

- **Proxmox, vCenter and ESXi**: list of machines, console, start, stop and snapshots.
- **Wiki**: F1 opens the illustrated help, without an Internet connection.
- **Web page certificates**: an option on each entry avoids the warning of an iLO or iDRAC.

## 0.9.0 · One account per client

December 22, 2026

- **Shared accounts**: a password changed just once for several entries.
- **Folder settings**: account, domain, gateway and RDP options used by its entries.
- **Connection log**: who, when and for how long, with CSV export.
- **SSH commands**: one button per command above the terminal.
- **Password health**: weak ones, or unchanged for more than a year.
- **Removed**: the update notice of 0.8, back in another form in 0.17.

## 0.8.0 · Update notice

December 22, 2026

- **Update notice** at the bottom left, next to the version number.

## 0.7.0 · Launch groups

December 22, 2026

- **First start**: a page introduces Hublot, then an assistant brings over the entries from Remote Desktop Manager.
- **Launch groups**: all the entries needed for a job opened at once.
- **Templates** for multi-ping and the scanner, to repeat a check in one click.
- **Benchmark explained**, and five optimizations to choose from.
- **Settings** sorted into categories, Network tools redesigned, version shown at the bottom left.
- **Fixed**: left column that moved by itself, temperature missing from the bottom bar.

## 0.6.0 · iLO, iDRAC and a full review

December 22, 2026

- **iLO and iDRAC**: opened in a tab, credentials filled in.
- **Browser per web entry**: Hublot, the Windows default, Chrome, Edge or Firefox.
- **Faster**: with 5,000 entries, a frame is drawn in 0.8 ms instead of 61.6 ms.
- **Fixed**: renaming with F2, terminal and VNC shortcuts, copied password kept in the Windows history, backups stopped when the window is minimized.

## 0.5.0 · No other software needed

December 22, 2026

- **Built-in SSH**, with the server's fingerprint checked before any password.
- **SFTP files** next to the terminal.
- **VNC and remote PowerShell** in a tab.
- **RDM passwords** retrieved into the vault, on the same PC.
- **A single tab per entry**: one click shows the entry, a double-click opens the session.
- **Removed**: the launchers for PuTTY, WinSCP, MobaXterm and the other external tools.

## 0.4.0 · Sessions inside the window

December 22, 2026

- **RDP and SSH in a tab**, with side-by-side areas.
- **Built-in browser** for web pages.
- **Bitwarden**: credentials for entries and page filling.
- **Scheduled backups** to several folders, with verification.
- **RDP files** imported and exported without loss.
- **Eleven themes**, icon and color per entry and per folder.
- **Keep the PC awake** while Hublot is open.

## 0.3.0 · RDP options and network tools

December 21, 2026

- **Full RDP options**: display, local resources, programs, gateway.
- **Multi-ping**: statistics, curves and CSV export.
- **Network scanner**: name, MAC address, manufacturer and open ports.
- **Benchmark** of the PC, with six tests and a score.

## 0.2.0 · Relais becomes Hublot

December 21, 2026

- **New name**, new logo, light and dark themes.
- **Tabbed interface**: tree, favorites, recent entries and the Ctrl+K palette.
- **Remote Desktop Manager import**, with preview and duplicates.
- **Bottom bar**: processor, memory, disk and network.
- **Security**: clipboard cleared after 30 seconds, addresses checked before each launch.

## 0.1.0 · The starting point

December 21, 2026

- **Relais**, Hublot's first name: a single exe, with no installation or administrator rights.
- **Connection notebook**: RDP, SSH, VNC, web and PowerShell, sorted into folders, with search and favorites.
- **Vault encrypted** by a master password, in a file next to the exe.
- **First tools**: ping, ports, DNS, Wake-on-LAN, subnet and password generator.
