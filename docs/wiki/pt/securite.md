# Arquivos e segurança

## Os arquivos do Hublot

Tudo fica ao lado do `hublot.exe`.

| Arquivo | Conteúdo | Criptografado |
|---|---|---|
| `data.json` | Entradas, pastas, grupos, configurações | Opcional |
| `vault.bin` | Senhas | Sim |
| `hello.bin` | Chave do cofre, se o [Windows Hello](coffre.md) estiver ativado | Sim |
| `journal.jsonl` | Registro de conexões | Opcional |
| `hublot.log`, `hublot-ancien.log` | Registro técnico | Não |
| `scans.json` | Varreduras de rede salvas | Opcional |
| `releves.json` | Últimos estados lidos para a [visão geral](tableau.md) | Opcional |
| `layout.json` | Layout da janela | Opcional |
| `langue.txt` | Idioma escolhido | Não |
| `icons/` | Imagens importadas | Não |
| `webview/` | Cookies e cache das páginas web | Pelo Windows, em parte |
| `veille.json` | Configurações de energia do Windows a repor | Não |
| `avant-restauration/` | Cópias feitas antes de uma restauração ou criptografia | Cofre, e o caderno se estava criptografado |
| `data.json.vN.bak` | Cópia feita antes de uma conversão de formato | Não |

> Sem o caderno criptografado, os nomes dos servidores, as contas e os comandos SSH podem ser lidos por quem abrir essa pasta. Nunca escreva uma senha em um comando ou uma nota, e proteja o disco com o BitLocker.

## Criptografar o caderno

**Configurações › Senhas › Proteção do caderno › Criptografar caderno…** É opcional e reversível.

![A confirmação antes de criptografar](../img/pt/chiffrer.png)

- Os arquivos “Opcional” da tabela são criptografados com XChaCha20-Poly1305, como o cofre. A chave deles é gerada aleatoriamente e guardada **no cofre**.
- O Hublot pede a senha mestra a cada inicialização. Nada é exibido antes.
- Uma cópia verificada do caderno é feita logo antes, em `avant-restauration/`. Ela não é criptografada: quando estiver tranquilo, exclua-a pela mesma configuração.
- O Hublot avisa sobre as cópias ainda sem criptografia, ao lado do exe e nas suas pastas de backup. **Ele não exclui nada sem você.**

Os limites a conhecer:

- **Senha mestra esquecida, ou `vault.bin` perdido: o caderno também está perdido.** Mantenha um backup agendado, ele contém os dois.
- O registro técnico, os perfis das páginas web, seus backups antigos e os arquivos que você exporta (.rdp, CSV) continuam legíveis.
- Excluir uma cópia sem criptografia é uma exclusão comum: uma ferramenta de recuperação ainda pode encontrar pedaços dela no disco. O BitLocker protege melhor.
- Bloquear o cofre não esconde um caderno que já está aberto na tela.
- A otimização “Usar a placa de vídeo mais potente” não é aplicada: essa configuração é lida antes da abertura do caderno.
- Uma versão do Hublot anterior à 0.15 não lê um caderno criptografado. Use antes **Descriptografar…**.

## Windows Hello, o que muda

Sem a opção, só a senha mestra abre o cofre. Com ela, existe uma **segunda forma de entrar**: quem souber seu PIN do Windows e usar sua sessão pode abrir o cofre.

- O `hello.bin` contém a chave do cofre, criptografada. Para lê-la, é preciso uma assinatura que o Windows só fornece depois da sua impressão digital, do seu rosto ou do seu PIN. A chave do Windows não sai do PC.
- A senha mestra não é gravada em lugar nenhum, nem criptografada. O `vault.bin` não muda.
- O `hello.bin` não entra em nenhum backup. Copiado para outro PC, não serve para nada.
- Um PIN curto protege menos que uma senha mestra longa. Um programa malicioso executado na sua sessão também pode exibir uma solicitação do Windows Hello: aceite somente a que você acabou de pedir.

## O que o Hublot faz na rede

Ele contata somente as máquinas das suas entradas, as que você informa às ferramentas de rede, a VPN de uma pasta e, se você usar, o Bitwarden pelo `bw`. A cada inicialização, também pergunta ao GitHub o número da última versão, sem enviar nada do seu caderno nem do seu PC. Ele não envia nenhuma estatística e não instala nada sem sua autorização.

O [status em tempo real](clients.md) vem desativado. Depois de ativado, ele testa a porta das entradas da pasta a cada 30 segundos.

## As verificações

- **SSH**: impressão digital mostrada antes da senha; chave alterada recusada.
- **Host de salto SSH**: chave de cada servidor verificada; túnel aberto somente neste PC, enquanto a aba durar; nunca uma conexão direta no lugar.
- **Proxmox e vCenter**: certificado desconhecido mostrado antes de qualquer envio; certificado alterado sinalizado.
- **Web**: credenciais preenchidas somente no endereço da entrada; certificado desconhecido sinalizado, a não ser que você o tenha aceitado na [entrada](web.md).
- **OpenVPN**: o Hublot passa ao OpenVPN GUI o nome do perfil, nunca uma credencial, e lê o log dele para saber o status. Veja [OpenVPN](openvpn.md).
- **Programas externos**: host, usuário e domínio são conferidos e depois passados sem shell. Uma entrada importada não consegue inserir um comando.

## Atualizar o Hublot

Quando uma versão mais recente é publicada, o Hublot avisa e **Instalar a versão…** (“Instalar a…” em janela estreita) aparece no canto inferior esquerdo, ao lado do número da versão. Clique ali para ler as novidades e depois em **Instalar** ou **Mais tarde**. Para procurar você mesmo: o ícone no mesmo lugar, ou “atualização” na paleta Ctrl+K.

![A nova versão, as notas dela e o botão Instalar](../img/pt/mise-a-jour.png)

1. O Hublot baixa o `hublot.exe` para a pasta dele, com o nome `hublot.exe.nouveau`.
2. Confere o tamanho e o hash SHA-256, o que o GitHub publica junto com a versão. Um arquivo diferente é apagado, nunca executado.
3. O novo arquivo toma o lugar do exe antigo. **Reiniciar agora** fecha o Hublot e abre a nova versão. Você pode esperar: nada muda antes da reinicialização.

Se uma etapa falhar, a versão instalada continua em uso. Pré-lançamentos nunca são oferecidos.

> Esse hash prova que o arquivo é o publicado no GitHub, e nada mais: o exe não é assinado. Ele não protegeria contra uma conta do GitHub roubada.

## Voltar a uma versão anterior

Uma nova versão pode converter o caderno. Ela guarda o antigo como `data.json.vN.bak`. Para voltar da 0.19.0 para a 0.18.2: feche o Hublot, guarde o `data.json` à parte, renomeie `data.json.v18.bak` para `data.json` e depois reponha o exe da 0.18.2, disponível nas versões publicadas no GitHub. Você recupera o caderno de antes da atualização; o `vault.bin` não muda. Uma versão antiga demais se recusa a salvar um caderno mais recente, para não danificá-lo.
