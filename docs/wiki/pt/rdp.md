# Área de Trabalho Remota (RDP)

## No Hublot ou no mstsc

Por padrão, a área de trabalho aparece em uma aba. O Hublot usa o componente de Área de Trabalho Remota do Windows, o mesmo mecanismo do `mstsc`. A resolução acompanha o tamanho da aba, meio segundo depois da última mudança.

Alguns casos sempre abrem no `mstsc`, porque o componente não lida com eles:

- arquivo .rdp assinado;
- RemoteApp;
- vários monitores;
- host Azure AD / Entra ID, Remote Credential Guard ou administração restrita;
- console de uma máquina Hyper-V;
- servidor KDC.

## Fim de sessão e reconexão

| O que acontece | O que o Hublot faz |
|---|---|
| Você se desconecta ou encerra sua sessão do Windows | A aba fecha |
| A rede cai | No máximo cinco tentativas, após 2, 5, 10, 20 e 30 segundos. **Cancelar** as interrompe |
| Senha recusada, sessão assumida em outro lugar ou encerrada por um administrador | A aba fica, com a causa e **Reconectar** |
| Causa desconhecida | A aba fica |

- O Hublot **nunca** tenta de novo depois de uma recusa: sua conta poderia ser bloqueada.
- A mesma regra vale para o [SSH](ssh.md). Uma aba [VNC](vnc.md) sempre fica aberta: esse protocolo não diz quem encerrou.
- Se a [VPN do cliente](clients.md) caiu, o Hublot a restabelece na primeira tentativa, no caso de uma VPN do Windows que ele mesmo abriu.
- Para manter a aba depois de uma desconexão, desmarque **Configurações › Conexões › Fechar a aba quando eu me desconectar**.
- **Reconectar se a conexão for interrompida**, definida como **Não** na página **Experiência** de uma entrada, também desliga as tentativas automáticas.

![Uma sessão interrompida, aguardando a próxima tentativa](../img/pt/reconnexion.png)

## Servidor atrás de outro

Para uma área de trabalho acessível apenas a partir de um servidor SSH, escolha esse servidor em **Conectar via**, veja [SSH](ssh.md). Para um gateway de Área de Trabalho Remota da Microsoft, use a página **RD Gateway**.

## Para onde vai a senha

- **Aba do Hublot**: entregue em memória ao componente do Windows.
- **mstsc**: confiada ao Gerenciador de Credenciais do Windows, destino `TERMSRV/hôte`, para a sessão atual do Windows. É removida quando o `mstsc` fecha, no máximo depois de 60 segundos. Se já havia uma, ela é reposta.

A senha nunca fica em um arquivo .rdp nem em uma linha de comando.

## As páginas de opções

| Página | Conteúdo |
|---|---|
| Geral | Console (modo Admin), host Entra ID, máquina Hyper-V |
| Exibição | Tamanho da área de trabalho, tela inteira, vários monitores, zoom, cores, barra de conexão |
| Recursos locais | Som, microfone, teclas do Windows, teclado, área de transferência, impressoras, discos, cartões inteligentes, câmeras, USB |
| Programas | RemoteApp, programa inicial, programa local executado após a conexão |
| Experiência | Tipo de conexão, plano de fundo, fontes, animações, cache, compactação, reconexão |
| Autenticação | NLA, Entra ID, Remote Credential Guard, administração restrita, KDC |
| RD Gateway | Servidor de gateway, modo de conexão, exceção para endereços locais |
| Avançado | Mouse jiggler, UDP, workspace, balanceamento de carga, broker |

**Padrão** significa que o Hublot não grava a opção: o Windows mantém o próprio comportamento.

- **Hyper-V**: o identificador da máquina virtual leva a conexão pela porta 2179 do host.
- **Mouse jiggler**: quando o `mstsc` está em primeiro plano, ele move o mouse um pixel para lá e para cá, a cada 60 segundos por padrão. Só serve para as sessões abertas no `mstsc`.

## Arquivos .rdp

- **Importar**: menu, **Importar conexões…**, e escolha o arquivo. As chaves desconhecidas, a ordem delas e a codificação são mantidas.
- **Exportar**: clique direito na entrada, **Exportar para .rdp…**. Só as linhas que você alterou são regravadas.
- **Arquivo assinado**: enquanto nenhum campo assinado mudar, o Hublot usa o arquivo original, byte por byte. Se você alterar um deles, ele avisa antes de salvar, porque um broker RDS pode recusar um arquivo sem assinatura.
