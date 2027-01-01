# Coming from RDM, mRemoteNG or KeePass

First Remote Desktop Manager (RDM), then mRemoteNG and KeePass further down.

Coming from RDM takes three steps, in this order. **Passwords come last, separately.**

1. Export from RDM, without encrypting the file.
2. Import that file into Hublot.
3. Retrieve the passwords.

Hublot shows these three steps on first launch, in **menu › Migrate from RDM…**, in **menu › Import connections…** and in **Settings › Passwords**. You can stop after step 2 and resume later.

![The three steps](../img/en/migration.png)

## 1. Export from RDM, without encrypting the file

1. In RDM, open **File › Export › Export vault (.rdm)**.
2. Check **Include credentials**.
3. **Do not check “Encrypt with the master key”**: Hublot could not read anything.

These names may vary a little depending on your version of RDM. **Export vault (.xml)** gives the same content and works too.

The file isn't encrypted: delete it when you're done.

## 2. Import that file into Hublot

Click **I have my file: choose it**. Nothing is added until you click **Import**.

![The preview before import](../img/en/import.png)

From **menu › Import connections…**, the preview lets you uncheck entries, put everything in one folder and choose what to do with duplicates: skip them, complete the existing entry or import anyway. This tab also accepts a `.csv` or `.rdp` file, mRemoteNG's `confCons.xml`, a KeePass `.kdbx` database and Hublot's JSON export.

| In RDM | In Hublot |
|---|---|
| RDP | RDP |
| SSH, PuTTY, SSH tunnel | SSH |
| VNC | VNC |
| Web browser | Web |
| Remote PowerShell | PowerShell |
| Folder | Folder |

Credentials, documents and other types have no equivalent. They are listed, then left out.

At the end, Hublot says what remains to be done: “12 entries imported, 9 passwords to retrieve”.

## 3. Retrieve the passwords

This is a separate step: the export isn't enough, because RDM encrypts the passwords in it. Hublot asks RDM for them directly, on this PC, and stores them in your vault.

Click **Retrieve the passwords now**. Hublot opens your vault, then checks this PC and says what is missing:

| You need | To install it |
|---|---|
| Remote Desktop Manager | Run Hublot on the PC where you use RDM |
| PowerShell 7.6 or later | In the Terminal: `winget install --id Microsoft.PowerShell --source winget` |
| The Devolutions module | In PowerShell 7: `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force` |

Install what is missing, click **Check again**, then **Retrieve**.

The passwords go straight from RDM to the vault, with no intermediate file. Only entries that have none are completed. If several items with the same name have different passwords, the entry is left empty and flagged.

If reading stops partway, what is already in the vault stays there. **Retry** only asks for what is missing.

## My passwords are missing

That's normal right after the import: step 3 is still to be done.

- **Hublot shows “9 passwords to retrieve”**, on the home page and in the status bar. Click it and follow step 3. The reminder stays until the last password, even if you close Hublot.
- **You'd rather type them yourself**: click **I will type them myself**. The reminder disappears. You can always change your mind in **Settings › Passwords**.
- **“This file looks fully encrypted”**: it was probably exported with a master key, and only RDM can open it. Redo step 1, leaving **Encrypt with the master key** unchecked, then click **Choose another file**.
- **“This export was made without the credentials”**: you can carry on, step 3 will ask RDM for the passwords.
- **“With no password found in RDM”**: no RDM item has that name with a readable password. Edit the entry and type it in.
- **The same account is used everywhere**: a [shared account](clients.md) saves you from typing it again entry by entry. The entries it covers leave the reminder.

## Coming from mRemoteNG

Import `confCons.xml` directly, in `%APPDATA%\mRemoteNG` (or next to the program, in the portable version). Hublot doesn't modify this file.

| In mRemoteNG | In Hublot |
|---|---|
| RDP | RDP, with its gateway and screen settings |
| SSH1, SSH2 | SSH |
| VNC, ARD | VNC |
| HTTP, HTTPS | Web |
| PowerShell | PowerShell |
| Telnet | Telnet |
| Rlogin, RAW, external program | Not brought over, listed |

- **Passwords are not brought over**: mRemoteNG encrypts them and Hublot can't read them. The preview says how many. A [shared account](clients.md) saves you from typing them again one by one.
- **Settings not brought over** lists what Hublot doesn't have, such as the MAC address or the PuTTY session, with the number of connections affected.
- Folder inheritance is applied: each entry gets the inherited value.
- A **fully** encrypted file is refused. Turn that option off in mRemoteNG, save, import, then turn it back on.

## Coming from KeePass

Hublot reads a `.kdbx` database directly, without going through a plain-text export.

![Opening a KeePass database](../img/en/keepass.png)

1. **Menu › Import connections…**, then choose your database.
2. Enter its password and, if it has one, choose its key file. Hublot uses them once and doesn't keep them.
3. Check the preview, then import. The passwords go into your vault.

- The type comes from the address: `rdp://`, `ssh://`, `https://`… Without any hint, choose it in **Type to assign**.
- Groups become folders.
- The recycle bin, history, attachments and custom fields are not brought over. The preview counts them.
- A note protected in KeePass isn't brought over either: Hublot's notes aren't in the vault. Keep it in KeePass.
- A password that refers to another entry (`{REF:…}`) stays empty.
- Accepted formats: KDBX 3 and 4. A database protected by a YubiKey or encrypted with Twofish doesn't open.
- Opening can take up to a minute if the database is set to be slow.

## Exporting the notebook

**Menu › Export notebook (JSON)…** writes all entries, without any password.
