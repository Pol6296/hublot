# VNC e PowerShell

## VNC

A tela remota aparece em uma aba, com mouse, teclado e área de transferência.

- Protocolo RFB 3.3 a 3.8, codificações Raw, CopyRect e Zlib.
- Autenticação: nenhuma, ou senha VNC. Servidores que exigem outro método são recusados com uma mensagem.
- Porta padrão: 5900.

> O VNC não criptografa a sessão. Use-o apenas na rede local ou em uma VPN.

## PowerShell remoto

A aba abre uma sessão `Enter-PSSession` para o host, em um terminal.

- O host precisa aceitar o gerenciamento remoto (WinRM). No servidor, `Enable-PSRemoting` o ativa.
- Fora do domínio, o Windows pode exigir que o host esteja em `TrustedHosts` no seu PC.
- O próprio PowerShell pede a senha: o Hublot só informa o usuário.

## Abertura externa

**Configurações › Conexões › Comandos de abertura externa** aceita um programa e os argumentos dele, com `{host}`, `{port}` e `{user}`. Ele é executado sem shell. Um campo vazio mantém a abertura habitual.
