# Diagnóstico de uma conexão

Quando uma entrada não conecta, **Diagnosticar** procura onde está travando. O botão fica na entrada, no clique direito na árvore e acima de uma sessão com falha (**Encontrar a causa**).

![O diagnóstico de uma entrada](../img/pt/diagnostic.png)

| Etapa | O que é verificado |
|---|---|
| Nome (DNS) | O nome resolve para um endereço |
| Rede | A máquina responde ao ping |
| Porta | A porta aceita uma conexão, a recusa ou não responde |
| Serviço | RDP, SSH e VNC: é mesmo o serviço certo que responde |
| Certificado | Páginas web e hipervisores: reconhecido pelo Windows, aceito ou alterado |
| Chave do servidor | SSH: conhecida, desconhecida ou alterada |
| Autenticação | Há uma senha pronta, falta a senha, ou ela está em um cofre fechado |

Cada etapa diz o que foi **constatado**. Quando o Hublot supõe uma causa, ele escreve “provavelmente” e sugere o que verificar.

- **Parar** interrompe a busca. O que já foi constatado continua na tela.
- Para uma entrada [OpenVPN](openvpn.md), as etapas são o cliente, o perfil e depois o status lido no log.
- **Nenhuma senha é enviada.** Uma tentativa a mais poderia bloquear a conta. Por isso, uma recusa de credenciais vem da última tentativa de conexão, não do diagnóstico.
- Atrás de um host de salto SSH ou de um gateway RDP, só esse primeiro servidor é testado. A máquina final não é visível daqui.
- Um ping sem resposta não prova nada: muitos firewalls o bloqueiam.
- **Traçar rota** mostra por quais roteadores a conexão passa, veja [Ferramentas de rede](outils.md).
- **Copiar resultado** gera um texto sem senha, com as ações sugeridas, para colar em um chamado. Ele contém o nome e o endereço do servidor.
