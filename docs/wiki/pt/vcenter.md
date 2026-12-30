# vCenter e ESXi

Uma entrada vCenter funciona como uma entrada [Proxmox](proxmox.md): lista das máquinas, criação de entradas, console, energia e snapshots. O host pode ser um vCenter ou um ESXi isolado.

## Criar a entrada

1. **+ Nova › vCenter**.
2. Host: `vcenter.domaine.lan` ou o endereço de um ESXi.
3. Usuário: `administrator@vsphere.local`, ou `root` para um ESXi.
4. Senha: no cofre ou vinculada ao Bitwarden.

## Diferenças em relação ao Proxmox

- O Hublot usa a API SOAP do vSphere (`/sdk`), presente no vCenter e no ESXi.
- O endereço, o nome e o sistema vêm do VMware Tools. **Desligar** e **Reiniciar** também precisam dele.
- O nome de um snapshot é livre. Os snapshots são exibidos em árvore.
- **Console**: no vCenter, abre com um tíquete de uso único. Em um ESXi, o Hublot abre a página da máquina na interface web, onde você faz o login.
- **Interface web**: a página de login da VMware aparece, e o Hublot pode preenchê-la.

> Um ESXi com a licença gratuita só permite leitura pela API: a lista aparece, as ações são recusadas.

## Direitos necessários

| Para | Direitos no vSphere |
|---|---|
| Ver a lista | A função “Read-only” |
| Abrir um console | Virtual machine › Interaction › Console interaction |
| Iniciar e desligar | Virtual machine › Interaction › Power on, Power off, Reset |
| Snapshots | Virtual machine › Snapshot management |

> Esta parte foi testada em servidores simulados. Faça seu primeiro teste em uma máquina sem risco. Veja [o que foi testado](fiabilite.md).
