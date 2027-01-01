# Settings

Ctrl+, opens the settings, arranged in six categories. Each change is saved immediately.

## Appearance

**Language**: French, English, German, Spanish, Brazilian Portuguese, Russian, Japanese or Simplified Chinese. The change is immediate, wiki included. Your entries, notes and folders keep the words you wrote. If you make no choice, a notebook already in use stays in French.

Eleven themes, applied immediately. **Same as Windows** follows the Windows light or dark mode. The sun or moon button, at the top right, switches between your last light theme and your last dark theme.

![The themes](../img/en/themes.png)

**Text size**: the whole interface, from 80 to 150%, and the terminal separately, from 9 to 24. Ctrl and +, Ctrl and - also change the first one. Hublot keeps both from one start to the next.

**Left column**: three layouts, Classic, Compact and Comfortable, see [Interface](interface.md).

## Connections

- **Sessions**: whether or not to close the tab when you disconnect, see [RDP](rdp.md), and ask before closing a connected session.
- **At startup, reopen the sessions from last time**: ask, always or never, see below.
- **Performance**: whether to read a [server's performance](fiches.md) as soon as its entry is shown.
- **OpenVPN**: the client used by [OpenVPN](openvpn.md) entries.
- **Terminal**: program used to open SSH outside Hublot.
- **External launch commands**: for VNC, Web and PowerShell, see [VNC and PowerShell](vnc.md).
- **SSH commands**: the buttons shown above the [terminal](ssh.md).

## Resuming your sessions

Hublot remembers the open sessions when you close it. At the next startup, it offers to reopen them: check the ones you want, then **Reopen**. The setting can also reopen them without asking, or never reopen them.

![The offer to reopen sessions](../img/en/reprise.png)

- The vault opens first, if a session needs it.
- Sessions open one after the other. One that fails doesn't stop the next ones.
- A deleted entry, or one with the “Locked” status, isn't offered.
- After a crash, the offer is the same. Hublot keeps neither passwords nor session content.

## Passwords

Shared accounts, [vault locking](coffre.md), [notebook encryption](securite.md), [Windows Hello](coffre.md), health check, [Bitwarden](bitwarden.md) and retrieval from [Remote Desktop Manager](import.md).

## Backups

See [Backups](sauvegardes.md).

## System

- **Sleep**: prevents the PC from going to sleep while Hublot is open, see below.
- **Files**: the location of the notebook, the vault and the two logs.

## Preventing sleep

While Hublot is open, on mains power as well as on battery:

- the screen stays on, even after locking with Windows+L;
- closing the lid, the power button and the sleep button no longer put the PC to sleep. A button set to “Shut down” keeps its role.

To do this, Hublot changes the Windows power plan settings. The original values are kept in `veille.json` and restored when Hublot is closed or Windows shuts down. After a crash, they are restored at the next Hublot startup.

> Close Hublot before putting the PC in a bag: with the lid closed, it keeps running and heats up.

Windows keeps control in three cases: **Start › Sleep** chosen by hand, a nearly empty battery, and a policy imposed by your company.

## Performance

The **benchmark** runs six tests on fictitious data. 1000 corresponds to the reference PC: 2000 is twice as fast. It measures the processor, not the display or the network.

![The benchmark](../img/en/benchmark.png)

| Test | Where you feel it |
|---|---|
| Fuzzy search | Ctrl+K and the tree filter |
| JSON write and read back | Startup and every change |
| Folder tree | When the tree changes |
| .rdp file generation | Imperceptible for one connection |
| Encrypted vault | Unlocking, slow on purpose |
| RDM export parsing | During a migration |

Five **optimizations** are off by default. None of them modifies Windows.

| Optimization | What it costs |
|---|---|
| Give Hublot priority over other programs | Others may slow down a little |
| Keep full speed in the background | A bit more battery |
| Use the most powerful graphics card | Battery, heat and memory; active at the next startup |
| Turn off animations | Screens open more abruptly. Animations are also off if Windows turns them off |
| Measure the PC less often | Bottom bar updated every 10 seconds instead of 2 |
