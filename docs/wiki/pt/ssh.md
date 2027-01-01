# SSH e arquivos (SFTP)

O Hublot tem o próprio cliente SSH: terminal e transferência de arquivos passam por uma única conexão, sem programa externo.

## Primeira conexão a um servidor

O Hublot mostra a impressão digital do servidor **antes** de enviar a senha. Compare-a se puder e depois clique em **Confiar e continuar**. Ela é salva em `%USERPROFILE%\.ssh\known_hosts`, o arquivo do OpenSSH.

Se a chave de um servidor conhecido mudou, a conexão é recusada. Depois de uma reinstalação, remova a antiga com `ssh-keygen -R nom-du-serveur`.

## Ordem de autenticação

1. A senha da entrada, da conta compartilhada ou do Bitwarden.
2. Suas chaves `id_ed25519`, `id_ecdsa` e `id_rsa`, em `%USERPROFILE%\.ssh`. A frase secreta delas é pedida se for preciso.
3. A digitação, no máximo três tentativas.

As perguntas do servidor, como um código de uso único, aparecem na aba.

## Terminal

- Selecione com o mouse e Ctrl+C copia. Sem seleção, Ctrl+C interrompe o programa remoto.
- A roda do mouse volta no histórico. No `less` ou no `vim`, ela envia setas.
- Ctrl+Shift+K abre a paleta do Hublot.
- `exit` fecha a aba, a não ser que uma transferência de arquivo esteja em andamento.
- Depois de uma queda de rede, o Hublot [reconecta sozinho](rdp.md), no máximo cinco vezes. Já o programa remoto se perde: use `tmux` ou `screen` para mantê-lo.

## Comandos salvos

Um botão por comando aparece acima do terminal. **Um clique o executa na hora.** Eles são configurados em **Configurações › Conexões › Comandos SSH** e valem para todos os servidores.

> Não escreva senhas em um comando: o caderno não é criptografado.

## Enviar um comando a vários servidores

1. Abra as sessões SSH e clique no ícone de camadas, acima de um terminal.
2. Digite o comando ou escolha um salvo e marque os servidores.
3. **Continuar** mostra o comando e a lista. **Executar** o envia, com Enter.

![A confirmação antes do envio em grupo](../img/pt/groupee.png)

Cada terminal deve estar esperando um comando: no `vim` ou em um menu, o texto seria digitado ali. Uma sessão interrompida nesse meio-tempo não recebe nada.

## Conectar através de outro servidor

Para um servidor acessível apenas a partir de outro, o bastião:

1. Crie uma entrada SSH para o bastião e verifique se ela abre.
2. Na entrada do servidor escondido, escolha o bastião em **Conectar via**.

| Tipo | O que o Hublot faz |
|---|---|
| SSH | Abre a sessão por dentro da sessão do bastião |
| RDP | Liga uma porta deste PC ao servidor, pelo bastião |
| Página web | A página inteira passa pelo bastião, que também resolve os nomes internos |

- O endereço da entrada é o visto **a partir do bastião**.
- A chave de cada servidor é verificada, e cada pergunta diz qual servidor a faz. O bastião também pode passar por outro.
- Se o bastião estiver inacessível ou excluído, a conexão falha. O Hublot nunca tenta direto.
- No RDP, o Windows avisa que a identidade do servidor não foi verificada: o certificado dele não tem o endereço do túnel.
- A entrada sempre abre no Hublot. VNC, PowerShell, Proxmox e vCenter não passam por um host de salto, nem uma entrada RDP que tenha o próprio gateway ou que exija o `mstsc`.

> Enquanto a aba estiver aberta, os outros programas deste PC também podem usar a porta local do túnel, como com `ssh -L`. Ela não é visível pela rede.

## Arquivos

O botão **Arquivos** abre um painel SFTP ao lado do terminal.

- **Clique duplo**: abre uma pasta ou baixa um arquivo. Você também pode digitar um caminho.
- **Enviar arquivos…**: escolha-os no seu PC. O Hublot pergunta antes de substituir.
- **Arrastar do Explorador**: arquivos soltos no painel vão para a pasta exibida. Soltos no terminal, o painel se abre e o Hublot pergunta para onde enviar. Pastas não são enviadas.
- **Clique direito**: baixar, renomear, copiar o caminho, excluir.
- A exclusão é definitiva, e uma pasta precisa estar vazia.

## Abertura externa

**Configurações › Conexões › Terminal** escolhe entre o Windows Terminal, o `ssh.exe` e o PuTTY. A senha nunca é colocada na linha de comando: o programa a pede.
