# First steps

Hublot arranges your remote connections in a tree and opens them in tabs. It's a single file, `hublot.exe`, for Windows 10 and 11: nothing to install, no administrator rights.

![Hublot: the tree on the left, a server's entry on the right, the PC status at the bottom](../img/en/accueil.png)

## First launch

1. Put `hublot.exe` in a folder where you have write access. Hublot creates its files there.
2. Run it and choose your language from the eight offered. A page then introduces the software, and a wizard offers to bring over your Remote Desktop Manager connections (see [Coming from RDM](import.md)).
3. Create your first entry with **+ New** or Ctrl+N, give it a name and an address, then **Save**.
4. Double-click the entry in the tree: the session opens in a tab.

![The welcome page on first launch](../img/en/bienvenue.png)

## Words to know

| Word | What it is |
|---|---|
| Entry | A connection: a name, an address, a type and its settings |
| Notebook | All your entries, in `data.json` |
| Vault | Your encrypted passwords, in `vault.bin` |
| Session | An open connection, in a tab |
| Folder | Usually a client. `Clients/Acme` creates two levels |
| Shared account | A user name and password common to several entries |

## Staying up to date

Hublot lets you know at the bottom left when a new version is published, and installs it if you ask. Details are in [Files and security](securite.md).

## Taking Hublot elsewhere

Copy the whole folder to a USB stick or another PC. The vault opens anywhere with your master password. Details of each file are in [Files and security](securite.md).

> Avoid opening the same folder from two PCs at the same time: the last one to save wins.
