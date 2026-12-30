# vCenter と ESXi

vCenter のエントリは、[Proxmox](proxmox.md) のエントリと同じように使えます：マシンの一覧、エントリの作成、コンソール、電源操作、スナップショット。ホストには vCenter か単体の ESXi を指定します。

## エントリを作成する

1. **+ 新規 › vCenter**。
2. ホスト：`vcenter.domaine.lan` または ESXi のアドレス。
3. ユーザー：`administrator@vsphere.local`、ESXi の場合は `root`。
4. パスワード：保管庫に保存するか、Bitwarden に関連付けます。

## Proxmox との違い

- Hublot は vCenter と ESXi にある vSphere の SOAP API（`/sdk`）を使います。
- アドレス、名前、OS は VMware Tools から取得します。**シャットダウン** と **再起動** にも必要です。
- スナップショットの名前は自由です。スナップショットはツリーで表示されます。
- **コンソール**：vCenter では、1回限りのチケットで開きます。ESXi では、Web 画面のマシンのページを開くので、そこでログインします。
- **Web 画面**：VMware のログイン ページが表示され、Hublot が入力できます。

> 無償ライセンスの ESXi では、API は読み取りしか許可しません。一覧は表示されますが、操作は拒否されます。

## 必要な権限

| 目的 | vSphere の権限 |
|---|---|
| 一覧を表示する | 「読み取り専用」ロール |
| コンソールを開く | Virtual machine › Interaction › Console interaction |
| 起動と停止 | Virtual machine › Interaction › Power on, Power off, Reset |
| スナップショット | Virtual machine › Snapshot management |

> この機能は模擬サーバーで試しました。最初は影響のないマシンで試してください。[試したこと](fiabilite.md)を参照してください。
