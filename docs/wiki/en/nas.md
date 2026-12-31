# Synology and QNAP NAS

A **Synology** or **QNAP** entry opens the NAS interface in a tab and signs in on its own.

> This part has been tried on simulated sign-in pages, not yet on a real NAS. See [what was tried](fiabilite.md).

## Creating the entry

1. **+ New › Synology** or **QNAP**.
2. Host: the NAS address. Without a port, Hublot uses `https` and port 5001 for Synology, 443 for QNAP. Otherwise, write the whole address, such as `http://nas.lan:5000` or `http://nas.lan:8080`.
3. User name and password: in the vault or linked to Bitwarden.

## Sign-in on two pages

The NAS asks for the user name, then for the password on the next page. Hublot fills in the user name, moves on, waits for the password field, fills it in and submits.

- The password is only sent **once per tab**. A NAS blocks your address after several refusals.
- If it is refused, or after a sign-out, fix the entry then click **Fill**.
- A two-factor authentication code still has to be typed by you.
- Nothing is filled in if the page isn't at the entry's address.

## Your connection isn't private

A NAS often has a self-signed certificate. See [Web pages](web.md) to stop showing this warning.
