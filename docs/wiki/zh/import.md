# 从 RDM、mRemoteNG 或 KeePass 迁移

先讲 Remote Desktop Manager（RDM），mRemoteNG 和 KeePass 见下文。

从 RDM 迁移分三步，按以下顺序进行。**密码放在最后，单独处理。**

1. 从 RDM 导出，不加密文件。
2. 将此文件导入 Hublot。
3. 取回密码。

Hublot 在首次启动时、在 **菜单 › 从 RDM 迁移…**、**菜单 › 导入连接…** 以及 **设置 › 密码** 中显示这三个步骤。你可以在第 2 步之后停下，以后再继续。

![三个步骤](../img/zh/migration.png)

## 1. 从 RDM 导出，不加密文件

1. 在 RDM 中，打开 **文件 › 导出 › 导出保险库（.rdm）**。
2. 勾选 **包含凭据**。
3. **不要勾选“使用主密钥加密”**：否则 Hublot 什么也读不了。

这些名称可能因 RDM 版本而略有不同。英文版中为：**File › Export › Export vault (.rdm)**、**Include credentials** 和 **Encrypt with the master key**。**导出保险库（.xml）** 内容相同，也可以使用。

该文件未加密：完成后请删除它。

## 2. 将此文件导入 Hublot

点击 **我已有文件：选择它**。在你点击 **导入** 之前不会添加任何内容。

![导入前的预览](../img/zh/import.png)

从 **菜单 › 导入连接…** 进入时，可在预览中取消勾选条目、把全部内容归入一个文件夹，并选择如何处理重复项：忽略、补全现有条目或仍然导入。此标签页还接受 `.csv` 或 `.rdp` 文件、mRemoteNG 的 `confCons.xml`、KeePass 的 `.kdbx` 数据库以及 Hublot 的 JSON 导出文件。

| 在 RDM 中 | 在 Hublot 中 |
|---|---|
| RDP | RDP |
| SSH、PuTTY、SSH 隧道 | SSH |
| VNC | VNC |
| Web 浏览器 | Web |
| 远程 PowerShell | PowerShell |
| 文件夹 | 文件夹 |

凭据、文档和其他类型没有对应项。它们会被列出，然后略过。

最后，Hublot 会说明还需要做什么：“已导入 12 个条目，9 个密码待取回”。

## 3. 取回密码

这是单独的一步：仅靠导出文件还不够，因为 RDM 在其中加密了密码。Hublot 在此电脑上直接向 RDM 请求密码，并存入你的保险库。

点击 **立即取回密码**。Hublot 打开你的保险库，然后检查此电脑并说明缺少什么：

| 需要 | 安装方法 |
|---|---|
| Remote Desktop Manager | 在你使用 RDM 的电脑上运行 Hublot |
| PowerShell 7.6 或更新版本 | 在终端中：`winget install --id Microsoft.PowerShell --source winget` |
| Devolutions 模块 | 在 PowerShell 7 中：`Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force` |

安装缺少的组件，点击 **重新检查**，然后点击 **取回**。

密码直接从 RDM 进入保险库，没有中间文件。只补全没有密码的条目。如果多个同名记录的密码不同，该条目保持为空并会提示。

如果读取中途停止，已存入保险库的内容会保留。**重试** 只请求缺少的部分。

## 我的密码不见了

刚导入后这是正常的：还剩第 3 步。

- **Hublot 显示“9 个密码待取回”**，在主页和状态栏中。点击它并按第 3 步操作。提醒会一直保留到最后一个密码取回为止，即使你关闭过 Hublot。
- **你想自己输入**：点击 **我自己输入**。提醒消失。你随时可以在 **设置 › 密码** 中改变主意。
- **“此文件似乎整个被加密”**：它很可能是用主密钥导出的，只有 RDM 能打开。请重做第 1 步，不要勾选 **使用主密钥加密**，然后点击 **选择其他文件**。
- **“此导出文件不含凭据”**：你可以继续，第 3 步会向 RDM 请求密码。
- **“在 RDM 中未找到密码”**：RDM 中没有任何同名记录带有可读密码。请编辑该条目并输入密码。
- **到处使用同一个账户**：用[共享账户](clients.md)可避免逐个条目重新输入。它覆盖到的条目会从提醒中移除。

## 从 mRemoteNG 迁移

直接导入 `%APPDATA%\mRemoteNG`（便携版则在程序旁）中的 `confCons.xml`。Hublot 不会修改此文件。

| 在 mRemoteNG 中 | 在 Hublot 中 |
|---|---|
| RDP | RDP，包括其网关和屏幕设置 |
| SSH1、SSH2 | SSH |
| VNC、ARD | VNC |
| HTTP、HTTPS | Web |
| PowerShell | PowerShell |
| Telnet | Telnet |
| Rlogin、RAW、外部程序 | 不沿用，会列出 |

- **密码不会沿用**：mRemoteNG 将其加密，Hublot 无法读取。预览中会显示数量。用[共享账户](clients.md)可避免逐个重新输入。
- **未沿用的设置** 列出 Hublot 没有的内容，例如 MAC 地址或 PuTTY 会话，以及涉及的连接数量。
- 会应用文件夹继承：每个条目获得继承的值。
- **整个** 加密的文件会被拒绝。请在 mRemoteNG 中关闭该选项，保存、导入，然后再重新启用。

## 从 KeePass 迁移

Hublot 直接读取 `.kdbx` 数据库，无需经过明文导出。

![打开 KeePass 数据库](../img/zh/keepass.png)

1. **菜单 › 导入连接…**，然后选择你的数据库。
2. 输入数据库密码；如果它使用密钥文件，再选择密钥文件。Hublot 只使用一次，不会保存。
3. 检查预览，然后导入。密码会存入你的保险库。

- 类型根据地址判断：`rdp://`、`ssh://`、`https://`… 地址没有标明时，在 **指定类型** 中选择。
- 组会变成文件夹。
- 回收站、历史记录、附件和自定义字段不会沿用。预览中会列出它们的数量。
- KeePass 中受保护的备注同样不沿用：Hublot 的备注不在保险库中。请把它留在 KeePass 里。
- 引用另一个条目的密码（`{REF:…}`）保持为空。
- 支持的格式：KDBX 3 和 4。受 YubiKey 保护或用 Twofish 加密的数据库无法打开。
- 如果数据库被设置为慢速打开，打开过程可能长达一分钟。

## 导出连接簿

**菜单 › 导出连接簿（JSON）…** 写出所有条目，不含任何密码。
