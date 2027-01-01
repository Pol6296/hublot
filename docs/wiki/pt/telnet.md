# Telnet e porta serial

Para o console de um switch, de um roteador ou de um CLP. O [terminal](ssh.md) é o mesmo do SSH: copiar, colar, comandos salvos e envio para vários servidores.

> Testado somente com servidores e portas **simulados**, veja [O que foi testado](fiabilite.md).

## Telnet

![Uma sessão Telnet, com o aviso dela](../img/pt/telnet.png)

> O Telnet não criptografa nada: senha e comandos trafegam em texto puro. Use SSH assim que o equipamento oferecer e deixe o Telnet para a rede local ou uma VPN.

- Porta 23, que pode ser alterada na entrada.
- **Por padrão, você mesmo digita o usuário e a senha.** Uma caixa de seleção na entrada pede que o Hublot os envie quando o equipamento solicitar.
- O Hublot os envia uma única vez. Se forem recusados, ele nunca os reenvia sozinho, para não bloquear a conta. Assim que você digita uma tecla, ele passa o controle para você.
- As perguntas reconhecidas são em inglês e em francês: “login:”, “Password:”, “Mot de passe :”. Na dúvida, o Hublot não envia nada.
- `exit` deixa a aba aberta: o Telnet não diz quem encerrou a sessão.

## Porta serial

![O console serial de um switch](../img/pt/serie.png)

Conecte o cabo ou o adaptador USB e escolha a porta na entrada. A lista mostra as que o Windows enxerga.

| Configuração | Padrão |
|---|---|
| Velocidade | 9600 bauds |
| Bits de dados | 8 |
| Paridade | Nenhuma |
| Bits de parada | 1 |
| Controle de fluxo | Nenhum |

- **Break**, acima do terminal, envia o sinal que interrompe a inicialização de muitos equipamentos de rede.
- Uma porta só aceita um programa por vez. “COM3 já está em uso”: feche o PuTTY ou a outra aba e reconecte.
- Cabo desconectado: o Hublot avisa e tenta de novo algumas vezes.
- Caracteres ilegíveis quase sempre vêm de uma velocidade errada.
