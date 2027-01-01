# Network tools

The **Tools** tab, next to **Connections** in the left bar, gives all the tools in one click. The button to the right of **+ New** opens their page. When the **Tools** pane is showing, the page does not repeat its menu. They are built into Hublot and don't need administrator rights, except to apply a network profile.

![The Tools pane](../img/en/volet-outils.png)

![The network tools](../img/en/outils.png)

| Tool | What it does |
|---|---|
| Ping | Sends four pings and shows the response times |
| Traceroute | Shows the routers crossed on the way to a host, hop by hop |
| Ports | Tests TCP ports. Write `22, 80, 443-445` |
| DNS | Gives the IP addresses behind a name |
| Wake-on-LAN | Turns on a machine from its MAC address |
| Subnet | Calculates the mask, range, broadcast and number of hosts |
| Network profiles | Changes the address, gateway and DNS of an adapter in one click |
| Password | Generates a random password, without saving it |

- **Gray port**: closed or filtered by a firewall. Hublot can't tell them apart.
- **Wake-on-LAN**: the machine must allow it in its BIOS and network adapter. The broadcast address `255.255.255.255` doesn't leave the local network.

Two more complete tools open in the same place: [multi-ping](multiping.md) and the [network scanner](scanner.md).

## Traceroute

To find out **where** a connection gets lost between your PC and a server.

![The route to a server, hop by hop](../img/en/route.png)

Enter a host and click **Trace route**. The same button is on the entry and in the [diagnostics](diagnostic.md). Hublot makes three attempts per hop, 30 hops at most, in IPv4 or IPv6. **Stop** interrupts right away.

- **“no response”**: this router ignores the request, which is common. The measurement carries on, and only the last hop really counts.
- **Routing loop**: two routers send the packets back to each other. Fixing it is up to whoever manages them.
- **Destination not reached**: the server may ignore ping. Test its ports.
- **Export (CSV)** and **Copy** let you keep the table for a ticket.

## Network profiles

A profile keeps network adapter settings: automatic (DHCP) or fixed address, mask, gateway and DNS. IPv4 only.

![The network profiles](../img/en/profils-reseau.png)

Choose the adapter at the top: you see what it is currently using. Only active Ethernet and Wi-Fi adapters are listed. A VPN sometimes appears there as an Ethernet adapter: let its program configure it.

**Creating a profile**

1. Click **New profile** and give it a name.
2. Choose **Automatic address (DHCP)** or **Fixed address**, then fill in the fields. The mask is written `255.255.255.0`, `/24` or `24`. **Start from the current configuration** takes over the settings of the chosen adapter.
3. Click **Save**. The adapter doesn't change yet.

Three profiles are provided: **DHCP**, **DHCP + Google DNS** and **DHCP + Cloudflare DNS**. They can't be edited, but you can duplicate them.

**Applying a profile**

Click **Apply** next to the profile. Hublot shows the before and after, then waits for your confirmation. Open sessions and the VPN may drop.

Windows then asks for an administrator's permission. On an account without rights, you need to enter an administrator account. Hublot itself stays without rights. If you refuse, nothing changes.

Hublot reads the adapter again and only reports success if it really has the requested settings. On failure, it puts back the previous configuration and tells you what got in the way.

**Restoring**

**Restore previous configuration** puts back the settings the adapter had before the last profile, with the same confirmation. If the adapter has settings that Hublot won't be able to put back, it warns you before applying.
