# Entradas

Uma entrada descreve uma conexão. **+ Nova** oferece dezesseis tipos: RDP, SSH, VNC, [Telnet, Porta serial](telnet.md), PowerShell, [OpenVPN](openvpn.md), Web, iLO, iDRAC, Proxmox, vCenter, [Hyper-V](hyperv.md), Veeam, Synology e QNAP.

![O editor de uma entrada](../img/pt/editeur.png)

## Campos principais

| Campo | O que saber |
|---|---|
| Nome | Obrigatório. Aparece na árvore e na aba |
| Host | Nome DNS, endereço IPv4 ou IPv6, ou endereço web |
| Porta | Preenchida conforme o tipo: RDP 3389, SSH 22, VNC 5900, Web 443, PowerShell 5985 |
| Pasta | `/` separa os níveis, por exemplo `Clients/Acme` |
| Usuário e domínio | Vazios, podem vir da pasta ou de uma conta compartilhada |
| Credenciais | Veja abaixo |
| Abertura | Integrada (aba do Hublot) ou Externa (programa do Windows) |

## Credenciais

- **Senha salva**: criptografada no [cofre](coffre.md).
- **Sempre pedir a senha**: nada é salvo.
- **Nenhum**: o Hublot não fornece nada.
- **Conta compartilhada**: a escolhida na lista, veja [Clientes e pastas](clients.md).
- **Bitwarden**: o item vinculado tem prioridade sobre o cofre, veja [Bitwarden](bitwarden.md).

O editor dá uma **pontuação** à senha, de 0 a 4 (fraca, média ou forte), estima o tempo necessário para adivinhá-la e sugere melhorias. A pontuação depende apenas dessa senha. Tudo acontece neste PC, sem rede, veja [Cofre e análise](coffre.md).

## Organização

- **Etiquetas**: palavras separadas por vírgulas, encontradas pela busca.
- **Status**: Normal, Em manutenção, Fora de serviço ou Bloqueado, com uma mensagem. “Bloqueado” impede a conexão.
- **Data de expiração**: `AAAA-MM-JJ`. Uma entrada expirada mostra um aviso antes da conexão.
- **Prioridade**: as maiores primeiro, em uma pasta que você não ordenou à mão.
- **Título da aba**: substitui o nome na aba.

## Editar várias entradas

Selecione entradas na coluna da esquerda, com Shift ou Ctrl+Shift, e depois clique direito › **Editar as … conexões…**. Um clique direito em uma pasta oferece isso para todo o conteúdo dela.

![A janela de edição em grupo](../img/pt/plusieurs.png)

1. Marque só o que deve mudar. O resto fica como está.
2. **Prévia** lista cada entrada, o valor antigo e o novo. As entradas que não aceitam uma configuração ficam como estão, com o motivo.
3. **Aplicar** salva tudo de uma vez: ou tudo é salvo, ou nada muda.

**Desfazer a alteração** restaura tudo, inclusive as senhas, enquanto o Hublot estiver aberto e nenhuma dessas entradas tiver mudado desde então. A opção também aparece com Ctrl+K.

## Logotipo, ícone e cor

Cada entrada tem o logotipo do seu tipo: Windows para RDP, SSH, VNC, PowerShell, iLO, iDRAC, Proxmox, vCenter, ESXi, Veeam, Synology, QNAP ou OpenVPN. Um RDP para um console **Hyper-V**, ou cujo nome contém “Hyper-V”, recebe o logotipo do Hyper-V.

Uma entrada **Web** comum recebe o do fabricante citado no título: “FortiGate Lyon”, “Aruba Central”, “Sophos matriz” ou “UniFi”. Um endereço na porta 4444, a do console da Sophos, recebe o logotipo da Sophos. Caso contrário, é um globo.

Para trocar: **Editar**, aba **Interface**. Os outros logotipos ficam abaixo dos ícones. O primeiro quadro volta ao logotipo automático. As pastas podem usar os mesmos logotipos.

Aruba, HPE, vCenter, ESXi, Hyper-V, SSH, VNC, iLO e Sophos têm uma marca **desenhada para o Hublot**, porque o logotipo oficial deles não pode ser redistribuído livremente. Os outros vêm do Simple Icons. Todos estão no exe: nada é baixado.

![A escolha de um ícone ou logotipo](../img/pt/logos.png)

Escolha um ícone do conjunto integrado ou importe uma imagem PNG, SVG ou ICO de no máximo 2 MiB. Ela é copiada para `icons/`, ao lado do `hublot.exe`. A cor pode ser da paleta ou uma à sua escolha. As pastas têm as mesmas configurações, com um clique direito.

## Desempenho do servidor

A entrada de um servidor RDP, PowerShell ou SSH mostra o processador, a memória, o disco mais cheio e a rede. **Detalhes técnicos** acrescenta os programas mais ativos, a atividade dos discos, as placas de rede e a versão exata do sistema.

![O desempenho de um servidor, na entrada dele](../img/pt/performances.png)

- O Windows é lido por WMI: é preciso uma conta de **administrador** do servidor e a regra “Instrumentação de Gerenciamento do Windows (WMI)” aberta no firewall dele. O Linux é lido por SSH, com a conta da entrada; abra uma sessão uma vez para aceitar a chave do servidor.
- Nada é instalado no servidor. A leitura é feita a cada 3 segundos, **só enquanto a entrada está na tela**.
- Uma conta recusada nunca é reenviada sozinha: **Ler o desempenho** tenta de novo.
- Atrás de uma VPN, as medidas chegam quando uma sessão a utiliza. Através de um host de salto SSH, só o Linux pode ser lido. Através de um gateway RDP, nada.
- **Configurações › Conexões** permite ler só com um clique.

> Testado apenas neste PC e em servidores simulados, veja [O que foi testado](fiabilite.md).

## Ver a senha

**Mostrar**, ao lado da senha, a exibe em texto puro na entrada ou no editor. Com o cofre bloqueado, o Hublot pede antes a senha mestra.

- Ela se oculta sozinha depois de 30 segundos, quando o cofre é bloqueado, ou com **Ocultar**.
- Uma entrada que usa uma conta compartilhada mostra a da conta.
- Para usá-la em outro lugar, prefira **Copiar senha**: o que você seleciona à mão no editor entra no histórico do Windows.

## Senhas anteriores

Quando uma senha muda, o cofre guarda as cinco anteriores, com a data da mudança. **… anteriores**, ao lado da senha, mostra a lista: você pode exibir ou copiar uma, ou **Apagar tudo…**. Excluir a entrada também as apaga.

## Senha copiada

**Copiar senha** a coloca na área de transferência por 30 segundos. Ela não entra no histórico do Windows (Win+V) nem na sincronização dele.
