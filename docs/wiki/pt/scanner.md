# Scanner de rede

Ele encontra os dispositivos de uma ou várias faixas de endereços e as portas abertas deles.

![O scanner de rede](../img/pt/scanner.png)

> Faça varreduras somente nas redes sob sua responsabilidade. Uma varredura pode disparar um alerta de segurança.

## Faixas e portas

Escreva quantas faixas quiser, uma por linha, em IPv4: `192.168.1.0/24`, `10.0.0.1-10.0.0.50`, `10.0.0.1-50` ou um único endereço. Elas são varridas de uma só vez. Uma varredura aceita no máximo 65.536 endereços.

| Predefinição | Portas |
|---|---|
| Rápido | 21, 22, 23, 25, 53, 80, 135, 139, 443, 445, 3389, 5900, 8080, 8443 |
| Web | 80, 443, 8000, 8008, 8080, 8443, 8888, 9443 |
| Windows | 135, 139, 445, 3389, 5985, 5986 |
| Portas mais usadas | Cerca de cem: sistemas, servidores, bancos de dados, NAS, backups, hipervisores, impressoras, câmeras |
| Todas as portas | 1 a 65535, em todas as faixas |

Com mais de 1025 portas, o Hublot trabalha em duas fases: primeiro procura os dispositivos presentes, depois testa todas as portas de cada um, quatro dispositivos por vez. Um firewall que não responde deixa a varredura mais longa: pode levar até alguns minutos por dispositivo. Um dispositivo que não responde ao ping nem em uma porta comum não é encontrado.

## O que é medido

- Um dispositivo é encontrado se responder ao ping **ou** em uma das portas.
- O nome vem do DNS reverso.
- O endereço MAC só é visível na sua rede local. O fabricante é deduzido dele, se constar na pequena tabela integrada.
- **Serviços**: versão do SSH, título da página web… O Hublot só envia dados nas portas web; nas outras, apenas escuta.
- 64 endereços são sondados em paralelo. O tempo limite por porta começa em 300 ms.

## Com o resultado

Cada linha permite criar uma entrada, adicionar o dispositivo ao [multi-ping](multiping.md), testar as 65.535 portas dele ou preparar um Wake-on-LAN. O tipo da entrada é escolhido conforme as portas: 3389 dá RDP, 22 dá SSH, 443 ou 80 dá Web.

**Exportar (CSV)** salva a tabela, e **Modelos** guarda as faixas e as portas para a próxima vez.

## Comparar duas varreduras

1. No fim de uma varredura, clique em **Salvar esta varredura** e escolha o cliente.
2. Na varredura seguinte, salve-a também e clique em **Comparar…**.
3. Escolha a varredura **antes** e a varredura **depois**.

![A comparação de duas varreduras](../img/pt/scans.png)

- O Hublot lista os dispositivos que apareceram e sumiram, as portas abertas e fechadas, e os endereços que mudaram.
- Um dispositivo é reconhecido pelo endereço MAC ou, na falta dele, pelo IP. A última coluna diz qual foi usado.
- Só são comparados os endereços e as portas cobertos pelas **duas** varreduras. Uma mensagem avisa se elas forem diferentes.
- As varreduras ficam guardadas em `scans.json`, ao lado do caderno, e entram nos [backups](sauvegardes.md).
