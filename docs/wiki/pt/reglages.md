# Configurações

Ctrl+, abre as configurações, organizadas em seis categorias. Cada mudança é salva na hora.

## Aparência

**Idioma**: francês, inglês, alemão, espanhol, português do Brasil, russo, japonês ou chinês simplificado. A mudança é imediata, inclusive no wiki. Suas entradas, notas e pastas mantêm as palavras que você escreveu. Se você não escolher, um caderno já usado continua em francês.

Onze temas, aplicados na hora. **Igual ao Windows** segue o modo claro ou escuro do Windows. O botão de sol ou lua, no canto superior direito, alterna entre seu último tema claro e seu último tema escuro.

![Os temas](../img/pt/themes.png)

**Tamanho do texto**: toda a interface, de 80 a 150%, e o terminal à parte, de 9 a 24. Ctrl e +, Ctrl e - também mudam o primeiro. O Hublot guarda os dois de uma inicialização para outra.

**Coluna esquerda**: três layouts, Clássico, Compacto e Confortável, veja [Interface](interface.md).

## Conexões

- **Sessões**: fechar ou não a aba quando você se desconecta, veja [RDP](rdp.md), e perguntar antes de fechar uma sessão conectada.
- **Na inicialização, reabrir as sessões da última vez**: perguntar, sempre ou nunca, veja abaixo.
- **Desempenho**: ler ou não o [desempenho de um servidor](fiches.md) assim que a entrada dele aparece.
- **OpenVPN**: o cliente usado pelas entradas [OpenVPN](openvpn.md).
- **Terminal**: programa usado para abrir SSH fora do Hublot.
- **Comandos de abertura externa**: para VNC, Web e PowerShell, veja [VNC e PowerShell](vnc.md).
- **Comandos SSH**: os botões exibidos acima do [terminal](ssh.md).

## Retomar suas sessões

O Hublot lembra as sessões abertas quando você o fecha. Na próxima inicialização, ele se oferece para reabri-las: marque as que quiser e depois **Reabrir**. A configuração também permite reabri-las sem perguntar, ou nunca.

![A oferta de reabrir as sessões](../img/pt/reprise.png)

- O cofre é aberto primeiro, se uma sessão precisar dele.
- As sessões são abertas uma após a outra. Uma que falhe não interrompe as seguintes.
- Uma entrada excluída ou com o status “Bloqueado” não é oferecida.
- Depois de um travamento, a oferta é a mesma. O Hublot não guarda senhas nem o conteúdo das sessões.

## Senhas

Contas compartilhadas, [bloqueio do cofre](coffre.md), [criptografia do caderno](securite.md), [Windows Hello](coffre.md), análise, [Bitwarden](bitwarden.md) e recuperação a partir do [Remote Desktop Manager](import.md).

## Backups

Veja [Backups](sauvegardes.md).

## Sistema

- **Suspensão**: impede o PC de entrar em suspensão enquanto o Hublot estiver aberto, veja abaixo.
- **Arquivos**: o local do caderno, do cofre e dos dois registros.

## Impedir a suspensão

Enquanto o Hublot estiver aberto, na tomada ou na bateria:

- a tela continua ligada, mesmo depois de um bloqueio com Windows+L;
- fechar a tampa, o botão de energia e o botão de suspensão não fazem mais o PC suspender. Um botão configurado como “Desligar” mantém a função dele.

Para isso, o Hublot altera o plano de energia do Windows. Os valores originais são guardados em `veille.json` e repostos quando o Hublot é fechado ou o Windows é desligado. Depois de um travamento, são repostos na próxima inicialização do Hublot.

> Feche o Hublot antes de guardar o PC em uma mochila: com a tampa fechada, ele continua funcionando e esquenta.

O Windows continua mandando em três casos: **Iniciar › Suspender** escolhido à mão, bateria quase vazia e uma regra imposta pela sua empresa.

## Desempenho

O **benchmark** executa seis testes com dados fictícios. 1000 corresponde ao PC de referência: 2000 é duas vezes mais rápido. Ele mede o processador, não a tela nem a rede.

![O benchmark](../img/pt/benchmark.png)

| Teste | Onde você sente |
|---|---|
| Busca aproximada | Ctrl+K e o filtro da árvore |
| Gravação e releitura de JSON | Inicialização e cada alteração |
| Árvore de pastas | Quando a árvore muda |
| Geração de arquivos .rdp | Imperceptível para uma conexão |
| Cofre criptografado | Desbloqueio, lento de propósito |
| Análise de uma exportação do RDM | Durante uma migração |

Cinco **otimizações** vêm desativadas. Nenhuma altera o Windows.

| Otimização | O que ela custa |
|---|---|
| Dar ao Hublot prioridade sobre os outros programas | Os outros podem ficar um pouco mais lentos |
| Manter velocidade total em segundo plano | Um pouco mais de bateria |
| Usar a placa de vídeo mais potente | Bateria, calor e memória; vale a partir da próxima inicialização |
| Desativar animações | Aberturas visualmente mais bruscas. Elas também são desativadas se o Windows as desativar |
| Medir o PC com menos frequência | Barra inferior atualizada a cada 10 segundos em vez de 2 |
