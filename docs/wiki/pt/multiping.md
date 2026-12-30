# Multi-ping

Ele monitora vários hosts continuamente, como o PingInfoView.

![O multi-ping](../img/pt/multiping.png)

## Como usar

1. Escreva os hosts, um por linha, ou adicione a entrada selecionada ou a pasta inteira dela.
2. Ajuste o intervalo e o tempo limite.
3. **Iniciar**. Um clique em um cabeçalho ordena a tabela.

| Configuração | Inicial | Limites |
|---|---|---|
| Intervalo | 5 s | 1 a 3600 s |
| Tempo limite | 1000 ms | 100 a 10.000 ms |
| Número de hosts | | 256 no máximo |

## Ler a tabela

- **Status**: acessível, instável (uma falha entre os últimos pings), inacessível ou ainda sem ping.
- Tempo do último ping, média, TTL, porcentagem de falha, último sucesso e última falha.
- O **gráfico** mostra as 60 últimas respostas.
- Depois de três falhas seguidas, o nome é resolvido de novo: o endereço pode ter mudado.

**Exportar (CSV)** abre direto no Excel. **Zerar contadores** mantém os hosts.

## Modelos

**Modelos** salva a lista e as configurações dela com um nome, para executá-la de novo com um clique.

> Um firewall pode bloquear o ping de uma máquina que funciona. Nesse caso, verifique uma das portas dela com as [ferramentas de rede](outils.md).
