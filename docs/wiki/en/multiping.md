# Multi-ping

It monitors several hosts continuously, like PingInfoView.

![Multi-ping](../img/en/multiping.png)

## Usage

1. Write the hosts, one per line, or add the selected entry or its whole folder.
2. Set the interval and the timeout.
3. **Start**. Click a column header to sort the table.

| Setting | Default | Limits |
|---|---|---|
| Interval | 5 s | 1 to 3600 s |
| Timeout | 1000 ms | 100 to 10,000 ms |
| Number of hosts | | 256 at most |

## Reading the table

- **State**: reachable, unstable (a failure among the latest pings), unreachable or not pinged yet.
- Time of the last ping, average, TTL, failure percentage, last success and last failure.
- The **graph** shows the last 60 replies.
- After three failures in a row, the name is resolved again: the address may have changed.

**Export (CSV)** opens directly in Excel. **Reset counters** keeps the hosts.

## Templates

**Templates** saves the list and its settings under a name, to run it again with one click.

> A firewall may block ping to a machine that works. In that case, check one of its ports with the [network tools](outils.md).
