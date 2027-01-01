# Vault and passwords

The vault encrypts all your passwords in `vault.bin`, with a **master password** that only you know.

![Creating the vault](../img/en/coffre.png)

> Without the master password, the passwords can't be recovered. There is no back door.

## Day to day

- Hublot asks for the master password at the first connection that needs it, or right at startup if the “only at launch” box is checked.
- The vault locks itself after **3 hours** of inactivity, when you lock Windows, or immediately with Ctrl+L or the padlock.
- In **Settings › Passwords**, a slider sets this delay, from 5 minutes to 8 hours. The **Ask for the master password only at launch** box replaces it.
- **Only at launch**: this box keeps the vault open until Hublot is closed, even when Windows is locked. Lock it with Ctrl+L if you leave the PC to someone else.
- **Show** displays an entry's password for 30 seconds, see [Entries](fiches.md).
- The vault also keeps the five previous passwords of each entry and each account, encrypted the same way, see [Entries](fiches.md).
- Locking erases the passwords from memory. Open sessions carry on; to open another one, or to restore a dropped session, Hublot asks for the master password again.
- **Menu › Change master password…** re-encrypts the whole vault.

## Opening with Windows Hello

**Settings › Passwords › Windows Hello › Turn on…** Your fingerprint, face or Windows PIN then opens the vault. Optional, and off by default.

![Turning on Windows Hello](../img/en/hello.png)

> **Never tried on a real PC**, only in simulation. Keep your master password safe: it always opens the vault.

- Hublot asks for the master password to turn the option on, then Windows asks you to confirm two or three times.
- The vault window then shows a **Windows Hello** button. If Windows Hello is canceled, blocked or broken, you can still type the master password.
- The option turns itself off when you change the master password or restore a backup. It doesn't follow Hublot to another PC.
- **Turn off**, in the same place, deletes `hello.bin` and the key kept by Windows.

What this changes for security: see [Files and security](securite.md).

## Encryption

| Item | Choice |
|---|---|
| Key | Argon2id, 64 MiB of memory, 3 passes, 16-byte salt |
| Encryption | XChaCha20-Poly1305, new 24-byte nonce on every write |
| Writing | Temporary file, then replacement: a power cut doesn't leave a damaged vault |

A wrong password and a tampered file give the same error: the encryption can't tell them apart.

## Password health

**Menu › Password health** examines the whole vault on this PC. Each password gets a score from 0 to 4, on its own merits: **Weak** (0 or 1), **Fair** (2) or **Strong** (3 or 4). Those unchanged for more than a year are also flagged.

![Password health](../img/en/bilan.png)

The score estimates how many attempts it takes to guess the password. It takes into account length, common words, dates, repetitions and keyboard sequences.

- It depends only on the password: other entries don't count.
- Everything is calculated on this PC. Hublot doesn't query any service: it doesn't know whether a password has already leaked.
- An entry with no password in the vault has no score. When the vault is locked, nothing is shown.

Click a row to open the entry or account to fix.
