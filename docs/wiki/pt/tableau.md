# Visão geral

**Menu › Visão geral** mostra um cartão por cliente: o que o Hublot já sabe, e desde quando.

![A visão geral](../img/pt/tableau.png)

> Abrir esta página não envia nada pela rede. Ela relê o que o Hublot viu pela última vez.

| Linha | De onde vem a informação |
|---|---|
| Servidores | O [status em tempo real](clients.md), se estiver ativado para a pasta |
| Um hipervisor | A última leitura da entrada [Proxmox](proxmox.md), [vCenter](vcenter.md) ou [Hyper-V](hyperv.md) dele |
| Uma iLO ou uma iDRAC | A última leitura de [integridade](web.md), pedida pela entrada dela |
| Um servidor Veeam | A última leitura da entrada [Veeam](veeam.md) dele |
| Certificados | Os das páginas web que expiraram ou vão expirar, veja [Páginas web](web.md) |
| Últimas visitas | As três últimas conexões nesse cliente |

## Ler as cores

- **Vermelho**: um erro constatado. Servidor que não responde, backup com falha, repositório ou nó offline, certificado expirado. O cartão fica então com a borda vermelha.
- **Laranja**: um aviso, um certificado que expira em menos de 30 dias, uma leitura impossível ou um dado com mais de 24 horas.
- **Cinza**: um dado ausente. “Nunca lido” ou “Status em tempo real não ativado” não significam que está tudo bem.
- **Uma máquina desligada** é listada sem contar como erro: talvez esteja assim de propósito.

Quando a última leitura falha, o Hublot mantém a anterior, com a idade dela, e mostra o motivo da falha.

## Atualizar

Clique no nome do hipervisor, da placa iLO ou iDRAC ou do servidor Veeam e conecte-se. Enquanto a aba estiver aberta, os números são atualizados, exceto os de uma placa iLO ou iDRAC, relida só quando você pedir. Eles ficam guardados em `releves.json`, sem senha.

## O que é um cliente

**Um cliente =** escolhe o nível de pasta: principal, subpasta ou automático. No automático, uma pasta única como “Clients”, que contém todo o resto, é pulada.
