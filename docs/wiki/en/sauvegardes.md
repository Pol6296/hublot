# Backups

**Settings › Backups** copies your data to one or more folders: another disk, a share, OneDrive, Google Drive.

![The backup settings](../img/en/sauvegardes.png)

## Destination settings

- **Schedule**: every day at a fixed time, or at a regular interval.
- **Retention**: the number of copies kept. The oldest are deleted, and only those created by Hublot.
- **Back up now** starts a copy right away.
- The last success or error is shown. A failure also triggers a notification.

Schedules are checked every 30 seconds, while Hublot is open. A missed backup is done at the next startup. A failed backup is retried after 30 minutes.

## Knowing whether your backups are good

The **bottom bar** warns when no backup is scheduled, or when the last one is missing, has failed, is too old or is damaged. Click it to open this page.

Hublot reads back the latest copy of each destination after making it, at startup, then every 12 hours: files present, content identical to the original, notebook readable, vault recognized. The **Check** line gives the result. **Verify** runs this check again.

The **last 20 attempts** of each destination are kept, with the reason for each failure.

| | What it proves |
|---|---|
| Copy check | The files are there, intact and readable |
| Restore test | The notebook reads back entirely and the vault opens with your master password |

Only the test proves that you will be able to go back. Hublot shows the date of the last full test, and offers to redo it after 90 days.

> Backups from before 0.15 have no fingerprints. Hublot checks that they can be read, without being able to say whether a byte has changed.

## Content

Each copy is a `hublot-YYYYMMDD-HHMMSS` folder with the notebook, the vault still encrypted, the connection log, the saved scans, the imported icons and the SHA-256 fingerprint of each file. If the [notebook is encrypted](securite.md), its copy is too. It is written under a temporary name, verified, then renamed. The settings page reminds you what is encrypted and what isn't.

Not copied: the technical log, the pane layout and the sign-ins kept by web pages.

## Old notebook copies

Hublot copies the notebook before each format change, next to the exe (`data.json.vN.bak`). After an update, it offers once to delete the oldest ones. **Settings › Backups › Old notebook copies** does it whenever you like.

![The list of copies to delete](../img/en/copies.png)

The **two most recent** always stay, as does the one that lets you go back to the previous version. Nothing is deleted without your consent. A copy in a format newer than your Hublot is never offered.

## Restoring

**Settings › Backups › Restore a backup…** puts the notebook and the vault back to a past date.

![The list of backups to restore](../img/en/restaurer.png)

1. Close your sessions, then choose a date in the list. **Choose a folder…** is for another disk, or if the notebook is unreadable.
2. **Run a test** reads everything, without replacing anything. With the master password of that day, it also opens the backup's vault. Without it, it says so.
3. **Continue**, read what is going to change, then **Restore**.
4. Open the vault with the master password **from the day of the backup**.

- The current state is first copied into `avant-restauration/`, next to `hublot.exe`. It appears in the same list, so you can go back. The last five copies are kept.
- A damaged or incomplete backup is marked **unusable** and can't be chosen.
- If writing fails partway, the previous state is put back.
- A backup made before the notebook was encrypted puts it back in plain text. Hublot warns you.
- The connection log and the backup destinations remain today's.
- A backup made by a newer version of Hublot is refused.

## By hand

If Hublot no longer starts, close it, keep a copy of the folder, then copy `data.json`, `vault.bin`, `journal.jsonl`, `scans.json` and `icons/` from the backup next to `hublot.exe`.
