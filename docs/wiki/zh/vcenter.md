# vCenter 和 ESXi

vCenter 条目的用法与 [Proxmox](proxmox.md) 条目相同：虚拟机列表、创建条目、控制台、电源和快照。主机可以是 vCenter 或独立的 ESXi。

## 创建条目

1. **+ 新建 › vCenter**。
2. 主机：`vcenter.domaine.lan` 或某台 ESXi 的地址。
3. 用户名：`administrator@vsphere.local`，ESXi 则用 `root`。
4. 密码：存放在保险库中或关联到 Bitwarden。

## 与 Proxmox 的区别

- Hublot 使用 vSphere 的 SOAP API（`/sdk`），vCenter 和 ESXi 都提供。
- 地址、名称和操作系统来自 VMware Tools。**正常关机** 和 **重启** 也需要它。
- 快照名称不受限制。快照以树形显示。
- **控制台**：在 vCenter 上用一次性票据打开。在 ESXi 上，Hublot 打开 Web 界面中该虚拟机的页面，由你登录。
- **Web 界面**：显示 VMware 登录页，Hublot 可以填写它。

> 使用免费许可证的 ESXi 只允许通过 API 读取：列表可以显示，操作会被拒绝。

## 所需权限

| 用途 | vSphere 权限 |
|---|---|
| 查看列表 | “只读”角色 |
| 打开控制台 | 虚拟机 › 交互 › 控制台交互 |
| 启动和停止 | 虚拟机 › 交互 › 打开电源、关闭电源、重置 |
| 快照 | 虚拟机 › 快照管理 |

> 这部分是在模拟服务器上测试的。首次尝试请用没有风险的虚拟机。见[已尝试过的操作](fiabilite.md)。
