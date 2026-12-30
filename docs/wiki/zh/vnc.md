# VNC 和 PowerShell

## VNC

远程屏幕显示在标签页中，支持鼠标、键盘和剪贴板。

- RFB 协议 3.3 至 3.8，编码方式 Raw、CopyRect 和 Zlib。
- 身份验证：无，或 VNC 密码。要求其他方式的服务器会被拒绝，并显示提示信息。
- 默认端口：5900。

> VNC 不加密会话。请仅在局域网或 VPN 中使用。

## PowerShell 远程处理

标签页在终端中打开一个到主机的 `Enter-PSSession` 会话。

- 主机必须接受远程管理（WinRM）。在服务器上运行 `Enable-PSRemoting` 即可启用。
- 在域外，Windows 可能要求主机列在你电脑的 `TrustedHosts` 中。
- 密码由 PowerShell 自己询问：Hublot 只向它提供用户名。

## 在外部打开

**设置 › 连接 › 外部打开命令** 接受一个程序及其参数，可使用 `{host}`、`{port}` 和 `{user}`。程序不经 shell 启动。字段留空则保持通常的打开方式。
