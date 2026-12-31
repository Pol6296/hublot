# Network scanner

It finds the devices in one or more address ranges and their open ports.

![The network scanner](../img/en/scanner.png)

> Only scan networks you are responsible for. A scan can trigger a security alert.

## Ranges and ports

Write as many ranges as you like, one per line, in IPv4: `192.168.1.0/24`, `10.0.0.1-10.0.0.50`, `10.0.0.1-50` or a single address. They are scanned in one go. A scan accepts 65,536 addresses at most.

| Preset | Ports |
|---|---|
| Quick | 21, 22, 23, 25, 53, 80, 135, 139, 443, 445, 3389, 5900, 8080, 8443 |
| Web | 80, 443, 8000, 8008, 8080, 8443, 8888, 9443 |
| Windows | 135, 139, 445, 3389, 5985, 5986 |
| Most used ports | About a hundred: systems, servers, databases, NAS, backups, hypervisors, printers, cameras |
| All ports | 1 to 65535, on all ranges |

With more than 1025 ports, Hublot works in two stages: it first looks for the devices present, then tests all the ports of each, four devices at a time. A firewall that doesn't respond makes the scan longer: allow up to a few minutes per device. A device that responds neither to ping nor on a common port isn't found.

## What is measured

- A device is found if it responds to ping **or** on one of the ports.
- The name comes from reverse DNS.
- The MAC address is only visible on your local network. The manufacturer is deduced from it, if it's in the small built-in table.
- **Services**: SSH version, web page title… Hublot only writes to web ports and just listens on the others.
- 64 addresses are probed in parallel. The timeout per port is 300 ms by default.

## With the result

Each line lets you create an entry, add the device to [multi-ping](multiping.md), test its 65,535 ports or prepare a Wake-on-LAN. The entry type is chosen from the ports: 3389 gives RDP, 22 gives SSH, 443 or 80 gives Web.

**Export (CSV)** saves the table, and **Templates** keeps the ranges and ports for next time.

## Comparing two scans

1. At the end of a scan, click **Save this scan** and choose the client.
2. On the next scan, save it too, then click **Compare…**.
3. Choose the **before** scan and the **after** scan.

![The comparison of two scans](../img/en/scans.png)

- Hublot lists the devices that appeared and disappeared, the ports opened and closed, and the addresses that changed.
- A device is recognized by its MAC address, otherwise by its IP. The last column says which one was used.
- Only the addresses and ports covered by **both** scans are compared. A message warns you if they differ.
- The scans are kept in `scans.json`, next to the notebook, and follow the [backups](sauvegardes.md).
