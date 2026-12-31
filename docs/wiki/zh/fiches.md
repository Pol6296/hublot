# 条目

一个条目描述一个连接。**+ 新建** 提供十三种类型：RDP、SSH、VNC、PowerShell、[OpenVPN](openvpn.md)、Web、iLO、iDRAC、Proxmox、vCenter、Veeam、Synology 和 QNAP。

![条目编辑器](../img/zh/editeur.png)

## 主要字段

| 字段 | 须知 |
|---|---|
| 名称 | 必填。显示在树中和标签页上 |
| 主机 | DNS 名称、IPv4 或 IPv6 地址，或网址 |
| 端口 | 按类型自动填写：RDP 3389、SSH 22、VNC 5900、Web 443、PowerShell 5985 |
| 文件夹 | 用 `/` 分隔层级，例如 `Clients/Acme` |
| 用户名和域 | 留空时可取自文件夹或共享账户 |
| 凭据 | 见下文 |
| 打开方式 | 内置（Hublot 标签页）或外部（Windows 程序） |

## 凭据

- **已保存的密码**：加密存放在[保险库](coffre.md)中。
- **始终询问密码**：不保存任何内容。
- **无**：Hublot 不提供任何凭据。
- **共享账户**：使用在列表中选定的账户，见[客户和文件夹](clients.md)。
- **Bitwarden**：关联的项目优先于保险库，见 [Bitwarden](bitwarden.md)。

编辑器会给密码一个 **评分**，从 0 到 4（弱、中等或强），估算猜出它所需的时间并给出改进建议。分数只取决于这个密码本身。一切都在本机完成，不联网，见[保险库和检查报告](coffre.md)。

## 组织整理

- **标签**：用逗号分隔的词，可通过搜索找到。
- **状态**：正常、维护中、停用或已锁定，可附带一条消息。“已锁定”会阻止连接。
- **到期日期**：`YYYY-MM-DD`。已过期的条目在连接前显示警告。
- **优先级**：在未经手动排序的文件夹中，数值大的排在前面。
- **标签页标题**：在标签页上代替名称显示。

## 徽标、图标和颜色

每个条目带有其类型的徽标：RDP 用 Windows 徽标，此外还有 SSH、VNC、PowerShell、iLO、iDRAC、Proxmox、vCenter、ESXi、Veeam、Synology、QNAP 或 OpenVPN。连接到 **Hyper-V** 控制台的 RDP，或名称中含“Hyper-V”的 RDP，使用 Hyper-V 徽标。

普通的 **Web** 条目使用标题中提到的厂商徽标：“FortiGate Lyon”、“Aruba Central”、“Sophos siège”或“UniFi”。端口为 4444（Sophos 控制台端口）的地址使用 Sophos 徽标。否则显示地球图标。

要更换：点击 **编辑**，打开 **界面** 标签页。其他徽标在图标下方。第一个格子恢复自动徽标。文件夹可以使用相同的徽标。

Aruba、HPE、vCenter、ESXi、Hyper-V、SSH、VNC、iLO 和 Sophos 使用 **为 Hublot 绘制** 的标记，因为它们的官方徽标不可自由分发。其余来自 Simple Icons。全部内置于 exe 中：不下载任何内容。

![选择图标或徽标](../img/zh/logos.png)

可从内置图标集中选一个图标，或导入不超过 2 MB 的 PNG、SVG 或 ICO 图片。图片会复制到 `hublot.exe` 旁的 `icons/` 中。颜色可从调色板选取或自定义。文件夹也有同样的设置，通过右键单击打开。

## 查看密码

密码旁的 **显示** 会在条目或编辑器中以明文显示密码。保险库锁定时，Hublot 会先要求输入主密码。

- 30 秒后、保险库锁定时，或点击 **隐藏** 时，密码会重新隐藏。
- 使用共享账户的条目显示该账户的密码。
- 要在别处使用，请优先用 **复制密码**：在编辑器中手动选取的内容会进入 Windows 剪贴板历史记录。

## 复制的密码

**复制密码** 将密码放入剪贴板 30 秒。它不会进入 Windows 的剪贴板历史记录（Win+V），也不会被同步。
