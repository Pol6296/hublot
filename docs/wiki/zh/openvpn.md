# OpenVPN

**OpenVPN** 条目从 Hublot 打开某个客户的配置文件，例如“VPN Armateur”。建立连接并要求输入凭据的是 **OpenVPN GUI**。

![OpenVPN 条目：VPN 状态和断开连接按钮](../img/zh/openvpn.png)

## 需要什么

- **OpenVPN GUI**，随 OpenVPN for Windows 一起安装。Hublot 不安装任何东西，也不改动它的设置。
- **已导入** OpenVPN GUI 的 `.ovpn` 配置文件：它会出现在其菜单中。

> 不支持 **OpenVPN Connect**：该程序没有公开任何从其他软件打开指定配置文件的方法。

## 创建条目

1. **+ 新建 › OpenVPN**，然后填写名称和文件夹。
2. **配置文件**：从列表中选择；如果它已在 OpenVPN GUI 的文件夹中，也可通过 **文件…** 选择。
3. **保存**。

Hublot 只保存配置文件的 **名称**。它不读取、不复制、也不修改 `.ovpn` 文件。用户名和密码保留在 OpenVPN GUI 中。

如果安装了多个 OpenVPN GUI，请在 **设置 › 连接 › OpenVPN** 中选择使用哪一个。也可以在那里手动指定其路径。

## 显示的状态

| 状态 | Hublot 的依据 |
|---|---|
| 已断开连接 | 没有任何 OpenVPN 程序在使用该配置文件的日志 |
| 正在连接 | OpenVPN 正在运行，但尚未确认隧道，或正在重连 |
| 已连接 | 配置文件的日志表明隧道已建立 |
| 正在断开连接 | 指令已发出，OpenVPN 尚未结束 |
| 失败 | OpenVPN GUI 拒绝了，或 OpenVPN 提前停止 |
| 状态未知 | 无法读取日志。Hublot 不做猜测 |

“已连接”表示隧道已建立。客户的某台服务器仍可能已停机：这时请对其条目运行[诊断](diagnostic.md)。

## 须知

- 多双击一次不会重新启动任何操作：已连接或正在连接的配置文件保持原样。
- **断开连接** 只断开此配置文件。你的其他 VPN 保持连接，关闭 Hublot 不会断开任何连接。
- 在 **启动组** 中，请将 OpenVPN 条目放在第一位：Hublot 会等连接完成后再打开后续条目。
- 要让 VPN 随某个客户的会话自动打开和断开，见[客户 VPN](clients.md)。

> 此功能是用假的 OpenVPN GUI 和单台电脑上的隔离 OpenVPN 隧道测试的。尚未用真实的客户 VPN 测试过，见[已尝试过的操作](fiabilite.md)。
