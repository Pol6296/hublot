# Clients and folders

Three features save you from repeating the same settings for each of a client's servers.

## Shared accounts

A shared account holds a user name, a domain and a password. Every entry that uses it follows: you change the password in one place only.

- Create it in **Settings › Passwords › Shared accounts**, or from an entry with **New shared account…**.
- Deleting it also erases its password. Its entries go back to their own, or ask for it again.

## Grouping duplicate accounts

**Settings › Passwords › Group duplicate accounts…** looks, within a single client, for entries that connect with the same account. A client is a top-level folder.

![The duplicate accounts to group](../img/en/regrouper.png)

- Nothing is checked in advance: you choose each grouping and the account name.
- An entry with no saved password isn't compared. Entries linked to Bitwarden or imported from an .rdp file are left out.
- Each entry keeps its old user name and old password. Delete the shared account to go back.

## Folder settings

Right-click a folder, **Folder settings…**. The account, domain and RDP options chosen there apply to its entries and subfolders.

![The settings of a client folder](../img/en/dossier.png)

Hublot fills in an entry in this order:

1. What the entry itself specifies.
2. The nearest folder.
3. The folders above, up to the root.

- The folder's **account** is used for RDP, SSH and PowerShell entries that have neither a user name nor a password.
- An **RDP option** follows the folder as long as it keeps its default value in the entry.
- Clear **Fill in from the folder settings** in an entry to exclude it.

## Client VPN

In **Folder settings…**, choose the client's VPN. Hublot connects it before opening an entry from the folder, then waits up to 45 seconds. **Cancel** stops everything.

| Choice | What to fill in |
|---|---|
| Windows VPN | The connection, chosen from the list. Connect it once from Windows and save the password |
| Other program | The connect command and the disconnect command for Sophos, FortiClient, OpenVPN… |

- Hublot disconnects the VPN 5 seconds after the client's last tab is closed, **only if it opened it itself**.
- With another program, the VPN is considered connected when the entry's server responds. Behind an RDP gateway, it's when the command finishes without error.
- If the server already responds before launch, Hublot doesn't run the other program and tells you so. In that case, check that you're on the right network: two clients can use the same addresses.
- With RDP in a tab, Windows warns you if it can't verify the server's identity. You can change the level in the entry.
- A command that contains a password from the vault is refused: other programs could read it.
- An external program whose end Hublot can't see, such as PuTTY, keeps the VPN open until the PC shuts down or the VPN itself is closed.

## Live status

Check **Show whether servers respond** in the folder settings. Hublot then tests each entry's port every 30 seconds.

| Marker | Meaning |
|---|---|
| Solid dot | The port responds |
| Cross | The port doesn't respond |
| Empty ring | Unknown: not tested yet, result too old, or server behind an RDP gateway or an SSH jump host |

- Nothing is tested while the window is minimized. At most 16 tests run at once.
- Each test opens then closes a connection: some servers record it in their log.
- A port that responds doesn't prove the service works.

## Client page

Right-click a folder, **Client page…**: the contacts, the contract number and the instructions to read before you start. Everything is saved with the folder as you type. Each entry in the folder then shows a link to this page.

![A client's page](../img/en/client.png)

> Don't write any password there: the notebook is not the vault.

## Inventory

Right-click a folder, **Inventory…**: the list of its connections with their name, type, address, folder and tags, on a page to print or send. It contains no account, no password and no note.

## Launch groups

A group opens several connections in one go: the desktops, the web page and the terminal for a site visit, for example.

1. Right-click the client folder, **New launch group…**.
2. Check the entries. They will open in the order you check them.
3. Double-click the group to launch everything. The palette offers it too.

![The launch group editor](../img/en/groupe.png)

The vault is only asked for once. Deleting a group keeps its entries.
