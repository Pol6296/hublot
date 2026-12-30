# OpenVPN

Uma entrada **OpenVPN** abre o perfil de um cliente, por exemplo “VPN Armateur”, pelo Hublot. É o **OpenVPN GUI** que estabelece a conexão e pede o login.

![Uma entrada OpenVPN: status da VPN e botão para desconectar](../img/pt/openvpn.png)

## O que é preciso

- **OpenVPN GUI**, instalado com o OpenVPN para Windows. O Hublot não instala nada nem mexe nas configurações dele.
- O perfil `.ovpn` **já importado** no OpenVPN GUI: ele aparece no menu do programa.

> O **OpenVPN Connect** não é suportado: esse programa não documenta nenhuma forma de abrir um perfil específico a partir de outro software.

## Criar a entrada

1. **+ Nova › OpenVPN** e dê um nome e uma pasta.
2. **Perfil**: escolha-o na lista, ou por **Arquivo…** se ele já estiver nas pastas do OpenVPN GUI.
3. **Salvar**.

O Hublot guarda apenas o **nome** do perfil. Ele não lê o arquivo `.ovpn`, não o copia nem o altera. O login e a senha continuam no OpenVPN GUI.

Se houver vários OpenVPN GUI instalados, escolha qual usar em **Configurações › Conexões › OpenVPN**. O caminho também pode ser informado à mão ali.

## O status exibido

| Status | Em que o Hublot se baseia |
|---|---|
| Desconectado | Nenhum programa OpenVPN está usando o log desse perfil |
| Conectando | O OpenVPN está em execução, sem ter confirmado o túnel, ou está reconectando |
| Conectado | O log do perfil diz que o túnel foi estabelecido |
| Desconectando | A ordem foi dada, o OpenVPN ainda não terminou |
| Falha | O OpenVPN GUI recusou, ou o OpenVPN parou antes do fim |
| Status desconhecido | O log não pode ser lido. O Hublot não adivinha |

“Conectado” quer dizer que o túnel está estabelecido. Um servidor do cliente ainda pode estar desligado: nesse caso, use [Diagnosticar](diagnostic.md) na entrada dele.

## Bom saber

- Um clique duplo a mais não refaz nada: um perfil conectado, ou se conectando, é deixado como está.
- **Desconectar** derruba somente este perfil. Suas outras VPNs continuam ligadas, e fechar o Hublot não derruba nada.
- Em um **grupo de abertura**, coloque a entrada OpenVPN em primeiro: o Hublot espera a conexão terminar antes de abrir as seguintes.
- Para ligar e desligar uma VPN automaticamente com as sessões de um cliente, veja [VPN do cliente](clients.md).

> Este recurso foi testado com um OpenVPN GUI falso e um túnel OpenVPN isolado em um único PC. Ainda não foi testado com uma VPN real de cliente, veja [O que foi testado](fiabilite.md).
