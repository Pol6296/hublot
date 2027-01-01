# Logs

Hublot keeps two logs: one for connections, one for understanding a problem.

## Connection log

**Menu › Connection log** shows who connected, when and for how long.

![The connection log](../img/en/journal.png)

- Each line gives the start, the duration, the entry, the folder, the account used and the Windows user.
- Filter by folder, by period or by text. The total of the durations shown is calculated.
- **Export (CSV)** saves the lines shown: handy to account for a job.
- **Service report** creates a page to send to the client, see below.
- Click a line to open the entry, if it still exists.

Good to know:

- A session is recorded when it actually connects, not when it fails.
- A connection opened outside Hublot is recorded too, but only the duration of `mstsc` can be tracked. The others show “unknown”.
- The log is in `journal.jsonl`. It contains no password, but it isn't encrypted.

## Service report

1. Choose the client's folder, then the period. The search counts too.
2. Click **Service report** and save the page. It opens in your browser.
3. Send the file, or click **Print or save as PDF**.

The report gives the dates, durations, entry names and Windows user of each connection. It contains no address and no account. Read it before sending it: entry names appear exactly as you wrote them.

> **Time on site**: two connections open at the same time by the same person count only once. A connection with no known duration is not counted, and the report says so.

## Technical log

**Menu › Technical log** keeps what happens in Hublot: your actions, connections, errors and crashes. This is the place to look when something doesn't work.

![The technical log](../img/en/technique.png)

- The **Errors and crashes** filter goes straight to the problem. **Without clicks** shows what Hublot did.
- The search covers the message, date and time.
- Click a line to copy it. **Save a copy…** creates a text file with the lines shown.
- Its lines stay in French whatever language is chosen, except for the messages displayed on screen: a log sent in for help always reads the same way.
- When you close Hublot, each step is recorded: “Fermeture : enregistrement”, “Fermeture : onglets”… If Windows announces that Hublot has stopped working, the last line says where.
- If Hublot closed abruptly, it tells you at the next startup, and the log keeps the cause when it is known.

| Type | What is recorded |
|---|---|
| Action | Click on a button, menu or box, Ctrl+K palette command |
| Info | Tab opened or closed, connection, notebook saved, vault opened or locked, backup |
| Warning | Drop followed by a new attempt, vault refused, abrupt stop |
| Error | Any error message displayed on screen |
| Crash | Internal error in Hublot or a Windows component, with its location |

Good to know:

- The file is `hublot.log`, next to `hublot.exe`. At 2 MB, it becomes `hublot-ancien.log` and a new one starts: 4 MB at most in total.
- What you type never goes into it. Anything that looks like a password or token in a message is replaced with `***`.
- It contains server names and addresses, and it isn't encrypted. Reread a copy before passing it on.
- What happens inside a session (SSH commands, clicks in the remote desktop) isn't recorded.
- A power cut or a program killed by Windows leaves no cause: only the abrupt stop is reported.
