# Veeam

A Veeam entry shows the backup jobs, their last result and the state of the repositories, without opening the Veeam console.

![The jobs of a Veeam server](../img/en/veeam.png)

> This part has been tried on simulated servers, not yet on a real Veeam server. See [what was tried](fiabilite.md).

## Creating the entry

1. **+ New › Veeam**.
2. Host: the address of the Veeam Backup & Replication server. Port 9419, that of its API, is added if you don't give one.
3. User name: a Windows account that has a role in Veeam, such as `SERVEUR\administrateur`.
4. Password: saved in the vault or linked to Bitwarden.

To only look, the **Veeam Backup Viewer** role is enough. You need Veeam 11 or later, and port 9419 open between your PC and the server.

## Certificate

Veeam often has a self-signed certificate. Hublot shows its fingerprint and sends nothing before you accept it. If the certificate changes, Hublot stops and warns you.

## What you see

- **Jobs**: state, last result, last and next run. Running jobs, then failed ones, are at the top.
- **History**: the last 100 runs, with the Veeam message.
- **Repositories**: space used, in red above 90%.

Times are those given by the server. The page is read again every 30 seconds while the tab is visible.

## Start, retry, stop

Select a job. Each action asks for confirmation.

- **Start**: the job runs now, with its usual settings.
- **Retry failed**: only the failed objects are processed again.
- **Stop**: Veeam finishes the current object, then stops.

## If the connection is refused

The password is sent only once, so as not to lock the account. Correct it in the tab, then in the entry. An account protected by Veeam's two-factor authentication may be refused: in that case use a service account.
