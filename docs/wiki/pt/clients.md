# Clientes e pastas

Três recursos evitam repetir as mesmas configurações em cada servidor de um cliente.

## Contas compartilhadas

Uma conta compartilhada contém um usuário, um domínio e uma senha. Todas as entradas que a usam acompanham: você altera a senha em um só lugar.

- Crie-a em **Configurações › Senhas › Contas compartilhadas**, ou a partir de uma entrada com **Nova conta compartilhada…**.
- Excluí-la também apaga a senha dela. As entradas voltam a usar a própria senha, ou a pedem de novo.

## Agrupar contas repetidas

**Configurações › Senhas › Agrupar contas repetidas…** procura, em um mesmo cliente, as entradas que se conectam com a mesma conta. Um cliente é uma pasta de primeiro nível.

![As contas repetidas a agrupar](../img/pt/regrouper.png)

- Nada vem marcado: você escolhe cada agrupamento e o nome da conta.
- Uma entrada sem senha salva não é comparada. As vinculadas ao Bitwarden ou importadas de um arquivo .rdp ficam de fora.
- Cada entrada guarda o usuário e a senha antigos. Exclua a conta compartilhada para voltar atrás.

## Configurações da pasta

Clique direito em uma pasta, **Configurações da pasta…**. A conta, o domínio e as opções de RDP escolhidos valem para as entradas e subpastas dela.

![As configurações de uma pasta de cliente](../img/pt/dossier.png)

O Hublot completa uma entrada nesta ordem:

1. O que a própria entrada define.
2. A pasta mais próxima.
3. As pastas acima, até a raiz.

- A **conta** da pasta serve para as entradas RDP, SSH e PowerShell que não têm usuário nem senha.
- Uma **opção de RDP** segue a pasta enquanto continuar com o valor inicial na entrada.
- Desmarque **Completar com as configurações da pasta** em uma entrada para excluí-la disso.

## VPN do cliente

Em **Configurações da pasta…**, escolha a VPN do cliente. O Hublot a estabelece antes de abrir uma entrada da pasta e espera no máximo 45 segundos. **Cancelar** interrompe tudo.

| Escolha | O que informar |
|---|---|
| VPN do Windows | A conexão, escolhida na lista. Conecte-a uma vez pelo Windows, salvando a senha |
| Outro programa | O comando de conexão e o de desconexão do Sophos, FortiClient, OpenVPN… |

- O Hublot desliga a VPN 5 segundos depois de fechada a última aba do cliente, **somente se foi ele que a ligou**.
- Com outro programa, a VPN é considerada estabelecida quando o servidor da entrada responde. Atrás de um gateway RDP, é quando o comando termina sem erro.
- Se o servidor já responde antes da execução, o Hublot não executa o outro programa e avisa você. Nesse caso, verifique se está na rede certa: dois clientes podem ter os mesmos endereços.
- No RDP em uma aba, o Windows avisa se não conseguir verificar a identidade do servidor. O nível é alterado na entrada.
- Um comando que contenha uma senha do cofre é recusado: os outros programas poderiam lê-la.
- Um programa externo cujo término o Hublot não enxerga, como o PuTTY, mantém a VPN ligada até o PC ou a própria VPN serem desligados.

## Status em tempo real

Marque **Mostrar se os servidores respondem** nas configurações da pasta. O Hublot passa a testar a porta de cada entrada a cada 30 segundos.

| Marca | Significado |
|---|---|
| Ponto cheio | A porta responde |
| Cruz | A porta não responde |
| Anel vazio | Desconhecido: ainda não testado, resultado antigo demais, ou servidor atrás de um gateway RDP ou de um host de salto SSH |

- Nada é testado com a janela minimizada. No máximo 16 testes são feitos ao mesmo tempo.
- Cada teste abre e fecha uma conexão: alguns servidores a registram no log deles.
- Uma porta que responde não prova que o serviço funciona.

## Página do cliente

Clique com o botão direito em uma pasta, **Página do cliente…**: os contatos, o número do contrato e as instruções para ler antes de intervir. Tudo é salvo com a pasta enquanto você digita. Depois, cada entrada da pasta mostra um link para essa página.

![A página de um cliente](../img/pt/client.png)

> Não escreva nenhuma senha ali: o caderno não é o cofre.

## Inventário

Clique com o botão direito em uma pasta, **Inventário…**: a lista das conexões com nome, tipo, endereço, pasta e etiquetas, em uma página para imprimir ou enviar. Ela não contém contas, senhas nem notas.

## Grupos de abertura

Um grupo abre várias conexões de uma vez: as áreas de trabalho remotas, a página web e o terminal de um atendimento no cliente, por exemplo.

1. Clique direito na pasta do cliente, **Novo grupo de abertura…**.
2. Marque as entradas. Elas serão abertas na ordem em que você as marcar.
3. Dê um clique duplo no grupo para abrir tudo. A paleta também o oferece.

![O editor de um grupo de abertura](../img/pt/groupe.png)

O cofre é pedido uma única vez. Excluir um grupo mantém as entradas dele.
