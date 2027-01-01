# Ferramentas de rede

A aba **Ferramentas**, ao lado de **Conexões** na barra da esquerda, reúne todas as ferramentas a um clique. O botão à direita de **+ Nova** abre a página delas. Se o painel **Ferramentas** estiver visível, a página não repete o menu. Elas são integradas ao Hublot e não pedem direitos de administrador, a não ser para aplicar um perfil de rede.

![O painel Ferramentas](../img/pt/volet-outils.png)

![As ferramentas de rede](../img/pt/outils.png)

| Ferramenta | O que faz |
|---|---|
| Ping | Envia quatro pings e mostra os tempos de resposta |
| Traceroute | Mostra os roteadores atravessados até um host, salto por salto |
| Portas | Testa portas TCP. Escreva `22, 80, 443-445` |
| DNS | Informa os endereços IP por trás de um nome |
| Wake-on-LAN | Liga uma máquina a partir do endereço MAC dela |
| Sub-rede | Calcula a máscara, o intervalo, o broadcast e o número de hosts |
| Perfis de rede | Muda o endereço, o gateway e os DNS de uma placa com um clique |
| Senha | Gera uma senha aleatória, sem salvá-la |

- **Porta cinza**: fechada ou filtrada por um firewall. O Hublot não consegue distinguir os dois casos.
- **Wake-on-LAN**: a máquina precisa permiti-lo no BIOS e na placa de rede. O endereço de broadcast `255.255.255.255` não sai da rede local.

Duas ferramentas mais completas abrem no mesmo lugar: o [multi-ping](multiping.md) e o [scanner de rede](scanner.md).

## Traceroute

Para saber **onde** uma conexão se perde entre o seu PC e um servidor.

![A rota até um servidor, salto por salto](../img/pt/route.png)

Digite um host e clique em **Traçar rota**. O mesmo botão está na entrada e no [diagnóstico](diagnostic.md). O Hublot faz três tentativas por salto, no máximo 30 saltos, em IPv4 ou IPv6. **Parar** interrompe na hora.

- **“não responde”**: esse roteador ignora a solicitação, o que é comum. A medição continua, e só o último salto conta de verdade.
- **Loop de roteamento**: dois roteadores devolvem os pacotes um ao outro. O problema está com quem os administra.
- **Destino não alcançado**: talvez o servidor ignore o ping. Teste as portas dele.
- **Exportar (CSV)** ou **Copiar** guardam a tabela para um chamado.

## Perfis de rede

Um perfil guarda configurações de placa de rede: endereço automático (DHCP) ou fixo, máscara, gateway e DNS. Somente IPv4.

![Os perfis de rede](../img/pt/profils-reseau.png)

Escolha a placa no alto: você vê o que ela está usando no momento. Só as placas Ethernet e Wi-Fi ativas são listadas. Às vezes uma VPN aparece ali como uma placa Ethernet: deixe que o programa dela a configure.

**Criar um perfil**

1. Clique em **Novo perfil** e dê um nome a ele.
2. Escolha **Endereço automático (DHCP)** ou **Endereço fixo** e preencha os campos. A máscara pode ser escrita `255.255.255.0`, `/24` ou `24`. **Partir da configuração atual** copia as configurações da placa escolhida.
3. Clique em **Salvar**. A placa ainda não muda.

Três perfis já vêm prontos: **DHCP**, **DHCP + DNS Google** e **DHCP + DNS Cloudflare**. Eles não podem ser alterados, mas você pode duplicá-los.

**Aplicar um perfil**

Clique em **Aplicar** ao lado do perfil. O Hublot mostra o antes e o depois e espera sua confirmação. As sessões abertas e a VPN podem cair.

Em seguida, o Windows pede a autorização de um administrador. Em uma conta sem direitos, é preciso informar uma conta de administrador. O próprio Hublot continua sem direitos. Se você recusar, nada muda.

O Hublot relê a placa e só anuncia sucesso se ela estiver com as configurações pedidas. Em caso de falha, ele repõe a configuração de antes e diz o que travou.

**Restaurar**

**Restaurar a configuração anterior** repõe as configurações que a placa tinha antes do último perfil, com a mesma confirmação. Se a placa tiver configurações que o Hublot não conseguirá repor, ele avisa antes de aplicar.
