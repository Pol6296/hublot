# SSH and files (SFTP)

Hublot has its own SSH client: terminal and file transfer go through a single connection, with no external program.

## First connection to a server

Hublot shows the server's fingerprint **before** sending the password. Compare it if you can, then **Trust and continue**. It is saved in `%USERPROFILE%\.ssh\known_hosts`, the OpenSSH file.

If the key of a known server has changed, the connection is refused. After a reinstall, remove the old one with `ssh-keygen -R nom-du-serveur`.

## Authentication order

1. The password of the entry, the shared account or Bitwarden.
2. Your `id_ed25519`, `id_ecdsa` and `id_rsa` keys, in `%USERPROFILE%\.ssh`. Their passphrase is asked for if needed.
3. Typing it in, three tries at most.

The server's questions, such as a one-time code, are shown in the tab.

## Terminal

- Select with the mouse, then Ctrl+C copies. Without a selection, Ctrl+C interrupts the remote program.
- The wheel scrolls back through history. In `less` or `vim`, it sends arrow keys.
- Ctrl+Shift+K opens the Hublot palette.
- `exit` closes the tab, unless a file transfer is in progress.
- After a network drop, Hublot [reconnects on its own](rdp.md), five times at most. The remote program, however, is lost: use `tmux` or `screen` to keep it.

## Saved commands

One button per command is shown above the terminal. **One click runs it immediately.** They are set in **Settings › Connections › SSH commands**, and apply to all servers.

> Don't write a password in a command: the notebook isn't encrypted.

## Sending a command to several servers

1. Open the SSH sessions, then click the layers icon, above a terminal.
2. Type the command or choose a saved one, then check the servers.
3. **Continue** shows the command and the list. **Run** sends it, with Enter.

![The confirmation before sending to several servers](../img/en/groupee.png)

Each terminal must be waiting for a command: in `vim` or a menu, the text would be typed into it. A session that has dropped in the meantime receives nothing.

## Going through another server

For a server reachable only from another one, the bastion:

1. Create an SSH entry for the bastion and check that it opens.
2. In the hidden server's entry, choose the bastion in **Connect via**.

| Type | What Hublot does |
|---|---|
| SSH | It opens the session inside the bastion's |
| RDP | It links a port on this PC to the server, through the bastion |
| Web page | The whole page goes through the bastion, which also resolves internal names |

- The entry's address is the one seen **from the bastion**.
- The key of each server is verified, and each question says which server is asking it. The bastion can itself go through another one.
- If the bastion is unreachable or deleted, the connection fails. Hublot never tries directly.
- With RDP, Windows warns that the server's identity isn't verified: its certificate doesn't carry the tunnel's address.
- The entry always opens in Hublot. VNC, PowerShell, Proxmox and vCenter don't go through a jump host, nor does an RDP entry that has its own gateway or requires `mstsc`.

> While the tab is open, the other programs on this PC can also use the tunnel's local port, as with `ssh -L`. It isn't visible from the network.

## Files

The **Files** button opens an SFTP pane next to the terminal.

- **Double-click**: opens a folder or downloads a file. You can also type a path.
- **Upload files…**: choose them on your PC. Hublot asks before replacing.
- **Drag from Explorer**: files dropped on the pane go to the folder shown. Dropped on the terminal, the pane opens and Hublot asks where to send them. Folders can't be sent.
- **Right-click**: download, rename, copy the path, delete.
- Deletion is permanent, and a folder must be empty.

## Opening externally

**Settings › Connections › Terminal** chooses between Windows Terminal, `ssh.exe` and PuTTY. The password is never put on the command line: the program asks for it.
