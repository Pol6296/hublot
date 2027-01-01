# O que foi testado, e em quê

Esta página separa o que rodou em equipamentos reais do que só foi testado em servidores **simulados**. Um teste simulado verifica as respostas descritas na documentação do fabricante. Ele não prova que a sua versão responde da mesma forma.

| Recurso | Testes automáticos | Serviço real |
|---|---|---|
| Proxmox VE | Servidor simulado | **Nunca testado** |
| vCenter | Servidor simulado | **Nunca testado** |
| ESXi isolado | Servidor simulado | **Nunca testado** |
| Hyper-V | Host simulado | **Nunca testado** |
| Veeam Backup & Replication | Servidor simulado | **Nunca testado** |
| NAS Synology e QNAP | Páginas de login imitadas | **Nunca testado** |
| iLO e iDRAC, página web | Páginas de login imitadas | **Nunca testado** |
| iLO e iDRAC, integridade | Placas simuladas | **Nunca testado** |
| SSH, SFTP, host de salto e túneis | Servidor SSH de teste, neste PC | Nenhum equipamento real |
| Desempenho de um servidor | Windows: este PC. Linux: servidor SSH de teste | **Nunca testado** à distância |
| VNC | Servidor de teste, neste PC | Nenhum equipamento real |
| Telnet | Servidor simulado, neste PC | **Nunca testado** |
| Porta serial | Porta simulada e porta ausente deste PC | **Nunca testado** |
| RDP em uma aba | Porta fechada, teclado e cursor, sem área de trabalho remota | Nenhum servidor RDP nos testes |
| OpenVPN | OpenVPN GUI falso e túnel isolado entre dois programas deste PC | Nenhuma VPN de cliente, nenhuma ordem dada ao OpenVPN GUI verdadeiro |
| Importação do RDM e do mRemoteNG | Arquivos fictícios | Nenhum arquivo real do mRemoteNG |
| Importação do KeePass | Bancos de dados fictícios e bancos de teste públicos do KeePassXC | Nenhum banco de dados pessoal |
| Windows Hello | Assinador simulado | **Nunca testado** |
| Backup, restauração, caderno criptografado | Arquivos fictícios, no aplicativo | Somente pastas deste PC |

## Falhas simuladas

Para Proxmox, vCenter, ESXi e Veeam, os testes também cobrem:

- o servidor inacessível, lento demais ou interrompido no meio;
- uma página de erro no lugar da resposta esperada, uma resposta vazia ou incompleta;
- uma senha recusada, uma conta sem direito, uma sessão expirada, um código de dois fatores;
- um certificado desconhecido ou alterado.

Depois de uma senha recusada, o Hublot **nunca tenta de novo sozinho**: ele pede a senha outra vez.

## Primeiro teste em um servidor real

1. Use uma conta **somente leitura**.
2. Abra a entrada e compare a lista com a interface do fabricante.
3. Teste as ações (iniciar, snapshot…) em uma máquina sem risco.
4. Se houver diferença, **menu › Registro técnico** guarda a mensagem, sem senha.
