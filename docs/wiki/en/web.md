# Web pages, iLO and iDRAC

## Web page

The page opens in a tab, with WebView2, the Edge engine provided by Windows. The buttons let you go back, reload, fill in the sign-in details or open the page in the browser.

Cookies and cache are in `webview/`, next to `hublot.exe`. A web session therefore stays open from one time to the next.

## Autofill

Hublot fills in the page with the linked [Bitwarden](bitwarden.md) item, otherwise with the entry's password. It only does so if:

- the page is at the entry's address: same protocol, same host, same port. Going from `http` to `https` on the same host is accepted;
- the fields are empty;
- it is a sign-in page, with a single password field.

Hublot fills in, but you submit, except for a [NAS](nas.md), where it signs in all the way. The **Fill** button runs the operation again.

## Your connection isn't private

This warning is shown when Windows doesn't recognize the site's certificate. It's common on iLO, iDRAC, home routers and printers, whose certificate is self-signed.

To stop seeing it, open the entry with **Edit** and check **Certificate › Open without the warning**. The option is off by default and is set entry by entry.

- Hublot reads the site's certificate at each opening, then accepts that one only. Another site with an invalid certificate stays blocked.
- The page has its own profile in `webview/cert-…`: you have to sign in to it a first time.
- An external browser keeps its warning.

> The site's identity is no longer verified: someone who hijacks the network could receive the filled-in password. Keep the option for a trusted network or a VPN.

## Certificate end date

Hublot warns you when the certificate of an `https` page expires in less than 30 days, or has expired: once a day at most. The date is also in the entry and in the [dashboard](tableau.md).

- It reads it when the page opens in a tab, and once a day for the entries that respond to the [live status](clients.md).
- The link is cut as soon as the certificate is received: no page is requested, no credentials are sent.
- A page opened behind an SSH server is not tracked.

## Behind another server

Choose an SSH server in **Connect via**: the page opens as if from that server, see [SSH](ssh.md). It has its own profile in `webview/via-…`: you have to sign in to it a first time.

## iLO and iDRAC

These two types open the page of an HPE or Dell management card. Hublot waits 20 seconds for forms that appear late or inside a frame.

## Server health

![A server's health, read through its iLO card](../img/en/sante.png)

**Health**, on the entry or with a right-click, reads the server's status from the card: disks, RAID, power supplies, fans, temperatures and memory, with the model, serial number and firmware. Problems are always at the top.

- The reading is made **when you ask for it**, never on its own. **Read again** updates it. The [dashboard](tableau.md) keeps the last result.
- Hublot only reads: it changes nothing and closes its session on the card at the end.
- “Not provided” means the card returned nothing. It isn't a failure.
- The first time, Hublot shows the certificate fingerprint and sends nothing before you agree.
- A refused password is never sent again on its own.
- It needs the **Redfish** interface, over HTTPS: iLO 4, 5 or 6, iDRAC 8 or 9. An iLO 3 or an old iDRAC 7 doesn't have it.

> Only tried against **simulated** cards, see [What was tried](fiabilite.md).

## Choosing the browser

In the entry, **Browser** offers Hublot, Windows default, Chrome, Edge or Firefox. Outside Hublot, autofill isn't possible: the password is copied for 30 seconds for you to paste.
