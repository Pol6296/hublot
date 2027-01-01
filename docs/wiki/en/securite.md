# Files and security

## Hublot's files

Everything is next to `hublot.exe`.

| File | Content | Encrypted |
|---|---|---|
| `data.json` | Entries, folders, groups, settings | Optional |
| `vault.bin` | Passwords | Yes |
| `hello.bin` | Vault key, if [Windows Hello](coffre.md) is on | Yes |
| `journal.jsonl` | Connection log | Optional |
| `hublot.log`, `hublot-ancien.log` | Technical log | No |
| `scans.json` | Saved network scans | Optional |
| `releves.json` | Last states read for the [dashboard](tableau.md) | Optional |
| `layout.json` | Window layout | Optional |
| `langue.txt` | Chosen language | No |
| `icons/` | Imported images | No |
| `webview/` | Web page cookies and cache | By Windows, partly |
| `veille.json` | Windows power settings to restore | No |
| `avant-restauration/` | Copies made before a restore or an encryption | Vault, and notebook if it was |
| `data.json.vN.bak` | Copy made before a format conversion | No |

> Without an encrypted notebook, server names, accounts and SSH commands can be read by anyone who opens this folder. Never write a password in a command or a note, and protect the disk with BitLocker.

## Encrypting the notebook

**Settings › Passwords › Notebook protection › Encrypt notebook…** Optional, and reversible.

![The confirmation before encrypting](../img/en/chiffrer.png)

- The files marked “Optional” in the table are encrypted with XChaCha20-Poly1305, like the vault. Their key is drawn at random and stored **in the vault**.
- Hublot asks for the master password at every startup. Nothing is shown before that.
- A verified copy of the notebook is made just before, in `avant-restauration/`. It is in plain text: delete it from the same setting once you're reassured.
- Hublot reports the copies still in plain text, next to the exe and in your backup folders. **It deletes nothing without you.**

Limits to know:

- **Master password forgotten, or `vault.bin` lost: the notebook is lost too.** Keep a scheduled backup, it contains both.
- The technical log, the web page profiles, your old backups and the files you export (.rdp, CSV) remain readable.
- Deleting a plain-text copy is an ordinary deletion: a recovery tool may still find pieces of it on the disk. BitLocker protects better.
- Locking the vault doesn't hide a notebook already open on screen.
- The “Use the most powerful graphics card” optimization isn't applied: this setting is read before the notebook is opened.
- A version of Hublot older than 0.15 can't read an encrypted notebook. Use **Decrypt…** first.

## Windows Hello, what it changes

Without the option, only the master password opens the vault. With it, there is a **second way in**: whoever knows your Windows PIN and uses your session can open the vault.

- `hello.bin` contains the vault key, encrypted. Reading it takes a signature that Windows only gives after your fingerprint, face or PIN. The Windows key never leaves the PC.
- The master password isn't written anywhere, even encrypted. `vault.bin` doesn't change.
- `hello.bin` goes into no backup. Copied to another PC, it is useless.
- A short PIN protects less than a long master password. A malicious program running in your session can also show a Windows Hello request: only accept one you have just asked for.

## What Hublot does on the network

It only contacts the machines in your entries, those you give to the network tools, a folder's VPN and, if you use it, Bitwarden through `bw`. At every startup, it also asks GitHub for the number of the latest version, without sending anything from your notebook or your PC. It sends no statistics and installs nothing without your consent.

[Live status](clients.md) is off by default. Once turned on, it tests the port of the folder's entries every 30 seconds.

## The checks

- **SSH**: fingerprint shown before the password; changed key refused.
- **SSH jump host**: key of each server verified; tunnel open on this PC only, for as long as the tab lasts; never a direct connection instead.
- **Proxmox and vCenter**: unknown certificate shown before anything is sent; changed certificate reported.
- **Web**: sign-in details filled in only at the entry's address; unknown certificate reported, unless you accepted it in the [entry](web.md).
- **OpenVPN**: Hublot gives OpenVPN GUI the profile name, never a sign-in, and reads its log to know the state. See [OpenVPN](openvpn.md).
- **External programs**: host, user and domain are checked, then passed without a shell. An imported entry can't slip in a command.

## Updating Hublot

When a newer version is published, Hublot announces it and **Install version…** (“Install…” in a narrow window) appears at the bottom left, next to the version number. Click it to read what's new, then **Install** or **Later**. To check yourself: the icon in the same place, or “update” in the Ctrl+K palette.

![The new version, its notes and the Install button](../img/en/mise-a-jour.png)

1. Hublot downloads `hublot.exe` into its folder, under the name `hublot.exe.nouveau`.
2. It checks its size and SHA-256 fingerprint, the one GitHub publishes with the version. A different file is erased, never run.
3. It takes the place of the old exe. **Restart now** closes Hublot and opens the new version. You can wait: nothing changes before the restart.

If a step fails, the current version stays in service. Pre-releases are never offered.

> This fingerprint proves that the file is the one published on GitHub, and nothing more: the exe isn't signed. It wouldn't protect against a stolen GitHub account.

## Going back to a previous version

A new version may convert the notebook. It keeps the old one as `data.json.vN.bak`. To go back from 0.19.0 to 0.18.2: close Hublot, set `data.json` aside, rename `data.json.v18.bak` to `data.json`, then put back the 0.18.2 exe, available in the releases published on GitHub. You get back the notebook from before the update; `vault.bin` doesn't change. A version that is too old refuses to save a newer notebook, so as not to damage it.
