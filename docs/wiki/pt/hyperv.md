# Hyper-V

Uma entrada Hyper-V abre a lista das máquinas virtuais de um host Windows, sem página web nem programa para instalar.

![As máquinas de um host Hyper-V](../img/pt/hyperv.png)

> Testado somente com um host **simulado**. Comece por uma máquina sem risco. Veja [O que foi testado](fiabilite.md).

## Criar a entrada

1. **+ Nova › Hyper-V**.
2. Host: o nome ou o endereço do servidor Hyper-V, sem porta.
3. Usuário: `SRV-HV01\admin` para um host fora do domínio; caso contrário, uma conta do domínio. Se ficar vazio, o Hublot usa sua conta do Windows.

O host precisa ter Windows Server 2012 ou mais recente. Clusters não são compatíveis: crie uma entrada por host.

## O que o host precisa permitir

O Hublot não altera nada no host. Se a conexão for recusada, verifique no host:

| Mensagem | O que verificar |
|---|---|
| Acesso negado | A conta está nos grupos “Administradores do Hyper-V” e “Usuários COM Distribuídos” |
| O RPC (porta 135) não responde | O firewall libera “Instrumentação de Gerenciamento do Windows (WMI)” |
| Não foi possível verificar a conta | Host fora do domínio: escreva o usuário no formato `SRV-HV01\admin` |
| Serviço parado | O serviço Hyper-V (`vmms`) está em execução |

Um [host de salto SSH](ssh.md) não serve aqui: ele não transporta esse tipo de conexão. Use uma VPN.

## A lista

- O endereço e o sistema de uma máquina vêm dos serviços de integração do Hyper-V. Sem eles, ficam vazios.
- O clique duplo, **Criar entradas…** e o clique direito funcionam como no [Proxmox](proxmox.md).
- Uma máquina sem endereço conhecido também pode ter uma entrada: ela abre o console, pelo host.

## Console

**Console** mostra a tela da máquina em RDP, pela porta 2179 do host, mesmo que a rede dela esteja com falha. Uma entrada de console salva abre no `mstsc`, a Área de Trabalho Remota do Windows.

## Iniciar, desligar, reiniciar

Cada ação pede uma confirmação.

- **Desligar** e **Reiniciar** passam pelo sistema da máquina, sem forçar: um trabalho não salvo não se perde.
- **Reiniciar** exige um host com Windows Server 2016 ou mais recente. O Hublot envia a ordem, mas não vê quando ela termina.
- **Forçar desligamento** é como puxar o cabo da tomada.

## Snapshots

O Hyper-V também os chama de “pontos de verificação”. Você pode criá-los, voltar a eles ou excluí-los. O tipo, com ou sem memória, é o configurado na máquina.

> Um snapshot não é um backup. Restaurar apaga definitivamente tudo o que mudou desde então.
