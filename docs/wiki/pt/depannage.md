# Solução de problemas

Para uma conexão que falha, comece por **[Diagnosticar](diagnostic.md)** na entrada. Para o resto, abra **Menu › Registro técnico**, filtro **Erros e travamentos**, veja [Registros](journal.md).

| Problema | O que verificar |
|---|---|
| O Hublot pede uma senha a cada conexão | A entrada não tem senha no cofre. Depois de uma importação do RDM, é preciso [recuperá-las](import.md) |
| O cofre é bloqueado com frequência | Ajuste o tempo em **Configurações › Senhas** |
| A aba fecha quando me desconecto | É de propósito. Desmarque isso em **Configurações › Conexões** |
| O Hublot não reconecta sozinho | Ele só faz isso depois de uma queda de rede, nunca depois de uma recusa, veja [RDP](rdp.md) |
| A VPN não abre | Conecte-a uma vez pelo Windows, salvando a senha, veja [Clientes](clients.md) |
| Entrada OpenVPN: “não está instalado”, ou perfil não encontrado | É preciso o OpenVPN GUI, com o perfil já importado, veja [OpenVPN](openvpn.md) |
| Entrada OpenVPN: fica em “Conectando” | O OpenVPN GUI talvez esteja esperando seu login: veja a janela dele |
| Uma entrada RDP abre no mstsc | Ela usa uma opção que a aba não suporta, veja [RDP](rdp.md) |
| SSH: a chave do servidor mudou | Confirme que o servidor foi reinstalado e depois use `ssh-keygen -R nom-du-serveur` |
| Salto: “não permite saltos” | O bastião tem `AllowTcpForwarding no` na configuração do SSH |
| Túnel impossível | Abra antes a entrada do bastião sozinha, veja [SSH](ssh.md) |
| SSH: nenhum método aceito | O servidor recusa a senha e suas chaves. Verifique a configuração dele |
| A página web fica em branco | Abra-a com o botão do navegador. No Windows 10, o WebView2 pode estar faltando |
| “Sua conexão não é particular” | Certificado autoassinado. Você pode aceitá-lo na entrada, veja [Páginas web](web.md) |
| O preenchimento é recusado | O endereço da página é diferente do da entrada, veja [Páginas web](web.md) |
| Proxmox ou vCenter: certificado alterado | Normal depois de uma renovação. Caso contrário, não o aceite |
| Uma VM não tem endereço | O agente QEMU ou o VMware Tools não está ativo na máquina |
| Uma ação em uma VM é recusada | A conta não tem o direito, veja [Proxmox](proxmox.md) e [vCenter](vcenter.md) |
| Um host não responde ao ping | O firewall dele talvez bloqueie o ping. Teste uma porta |
| O scanner não mostra o endereço MAC | O dispositivo está atrás de um roteador |
| Os ícones da janela estão mal posicionados | Menu › Layout › Redefinir layout |
| O PC entra em suspensão mesmo assim | Marque **Configurações › Sistema › Suspensão** e veja em [Configurações](reglages.md) os casos que continuam com o Windows |
| O Windows diz que o Hublot parou de funcionar ao fechar | Nada se perde: tudo é salvo antes. Abra o [registro técnico](journal.md): as últimas linhas “Fermeture” dizem em qual etapa |
| O Hublot diz que não foi fechado normalmente | O [registro técnico](journal.md) mostra o que aconteceu antes, e a causa se for conhecida |
| O caderno está ilegível ou perdido | **Configurações › Backups › Restaurar um backup…** |
| “Seu caderno está criptografado”, e o cofre é recusado | `vault.bin` e `data.json` precisam vir da mesma pasta. Caso contrário, restaure um [backup](sauvegardes.md) |
| A barra inferior sinaliza um backup | Clique nela: a linha **Verificação** dá o motivo |
| A atualização falha | O Hublot diz o motivo, e a versão instalada continua. A pasta dele precisa permitir gravação, e o GitHub precisa estar acessível. Caso contrário, substitua o `hublot.exe` à mão |
| O caderno está somente para leitura | Ele vem de uma versão mais recente do Hublot |
