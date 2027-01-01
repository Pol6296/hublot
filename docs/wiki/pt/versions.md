# Notas de versão

O que cada versão do Hublot acrescentou, melhorou e corrigiu. A mais recente fica no topo.

> Testado apenas em simulações: Windows Hello, iLO, iDRAC, Proxmox, vCenter, Hyper-V, Veeam, NAS, Telnet e porta serial. Veja [O que foi testado](fiabilite.md).

## 0.21.0 · Desempenho, páginas de cliente e direito ao erro

1º de janeiro de 2027

- **Desempenho de um servidor** na entrada dele: processador, memória, discos e rede, com os detalhes técnicos. Windows e Linux, sem instalar nada.
- **Página do cliente**: contatos, número do contrato e instruções, a um clique de cada entrada.
- **Desfazer uma exclusão**: com um botão ou Ctrl+Z, senhas incluídas.
- **Senhas anteriores**: as cinco últimas de cada entrada ficam no cofre, com a data.
- **Inventário de um cliente**: a lista dos servidores, para imprimir ou enviar, sem contas nem senhas.
- **Arquivos arrastados** do Explorador para um servidor SSH.
- **Modo discreto**: um botão oculta os nomes de clientes e os endereços ao compartilhar a tela.

## 0.20.0 · Leitura mais confortável, relatórios e alertas

1º de janeiro de 2027

- **Relatório de intervenção**: uma página por cliente, com datas, durações e servidores, para enviar ou imprimir.
- **Certificados**: o Hublot avisa antes que o de uma página web expire.
- **Queda de um host**: o multi-ping envia uma notificação do Windows quando ele cai ou volta, mesmo com o Hublot minimizado.
- **Tamanho do texto** ajustável, para a interface e para o terminal, mantido de uma inicialização para outra.
- **Coluna da esquerda** oculta ou trazida de volta com Ctrl+B.
- **Páginas centralizadas**: Configurações, Visão geral, Integridade e Importação, como as ferramentas de rede.

## 0.19.1 · Ferramentas de rede mais claras

1º de janeiro de 2027

- **Um só menu** nas ferramentas de rede: a página não repete mais o do painel da esquerda.
- **Página centralizada**: o conteúdo se adapta à largura da janela e fica no meio.

## 0.19.0 · Retomar o trabalho, e mais hardware

1º de janeiro de 2027

- **Retomada das sessões**: ao iniciar, o Hublot propõe reabrir as da última vez.
- **Editar várias entradas** de uma vez, com prévia antes e opção de desfazer depois. Ctrl+E abre a janela.
- **Integridade de um servidor**: discos, RAID, fontes, ventoinhas e temperaturas, lidos na iLO ou na iDRAC.
- **Hyper-V**: máquinas, estado, snapshots e console, como no Proxmox e no vCenter.
- **Telnet e porta serial**: o console de um switch em uma aba, com o sinal Break.
- **Traceroute**, nas Ferramentas de rede, em cada entrada e no diagnóstico.
- **Importação do KeePass**: uma base KDBX 3 ou 4 entra direto no cofre.
- **Windows Hello** abre o cofre por impressão digital, rosto ou PIN. Desligado no início.
- **Cópias antigas do caderno**: o Hublot propõe fazer a limpeza.
- **Notas de versão**: esta página.

## 0.18.2 · Oito idiomas e perfis de rede

31 de dezembro de 2026

- **Idiomas**: francês, inglês, alemão, espanhol, português, russo, japonês e chinês, inclusive no wiki.
- **Perfis de rede**: endereço, gateway e DNS de uma placa alterados com um clique, com volta atrás.
- **Vindo do RDM**: três etapas na tela. Uma exportação criptografada é reconhecida e explicada.
- **Cofre**: bloqueio após 180 minutos sem atividade, ajustável com um controle deslizante.
- **Corrigido**: uma causa conhecida de travamento ao fechar, ligada aos drivers gráficos.

## 0.18.1 · A senha mestra quando você quiser

30 de dezembro de 2026

- **Prazo à escolha**: de 5 minutos a 8 horas sem atividade, ou apenas ao iniciar.
- **Corrigido**: uma recusa do OpenVPN que demora a chegar é exibida, em vez de ficar em “Conectando”.

## 0.18.0 · Ver o que está aberto

30 de dezembro de 2026

- **Entradas abertas**: uma marca na árvore mostra as entradas abertas e a que está na tela.
- **Três colunas à esquerda**: Clássico, Compacto ou Confortável.
- **Ver uma senha**: botão “Mostrar”, por 30 segundos, com o cofre aberto.
- **OpenVPN**: uma entrada abre o perfil de um cliente pelo OpenVPN GUI.
- **Logotipos** de Aruba, HPE, vCenter, ESXi e Hyper-V, desenhados para o Hublot.
- **Backups**: histórico das tentativas e lembrete para testar uma restauração.
- **Confirmação** antes de fechar uma sessão conectada.
- **Alterado**: cada senha é avaliada por si só, sem apontar as que servem a várias entradas.

## 0.17.0 · O Hublot se atualiza

30 de dezembro de 2026

- **Atualização integrada**: o Hublot anuncia uma nova versão, mostra as novidades e depois baixa, confere e substitui o exe quando você clica.
- **Verificar atualizações** quando quiser, ao lado do número da versão.
- **Corrigido**: um programa que para logo após iniciar não deixa mais a aba aberta.

## 0.16.0 · A árvore do seu jeito

30 de dezembro de 2026

- **Organizar a árvore**: arraste uma entrada ou pasta para cima, para baixo ou para dentro, ou use Alt+↑ e Alt+↓.
- **Selecionar várias entradas** com Shift+clique e depois movê-las, abri-las ou excluí-las juntas.
- **Excluir uma pasta inteira**, depois de ver a lista do que será apagado.
- **Logotipos automáticos** conforme o tipo e o nome da entrada: Windows, Proxmox, VMware, Veeam, Synology, Sophos…
- **Corrigido**: a janela de ícone e cor cabe em uma tela pequena.

## 0.15.0 · Mais confiável

30 de dezembro de 2026

- **Backups verificados**: o Hublot avisa sobre um backup ausente, antigo ou danificado.
- **Caderno criptografado**, opcional: nomes, endereços, contas e comandos.
- **Visão geral** por cliente: servidores inacessíveis, backups com falha, máquinas desligadas.
- **Diagnosticar** uma conexão: nome, rede, porta, certificado ou chave SSH.
- **Importação do mRemoteNG**, com prévia e duplicatas.
- **Filtros de busca** por cliente, tipo, conta ou estado.
- **Corrigido**: cursor que mudava sem parar, teclado perdido ao voltar a um terminal, entrada fechada sem aviso, senha recusada reenviada ao Proxmox ou ao vCenter.

## 0.14.0 · Veeam, NAS e scanner completo

24 de dezembro de 2026

- **Veeam**: tarefas de backup, histórico e espaço livre dos repositórios.
- **NAS Synology e QNAP**: usuário e depois senha preenchidos página a página.
- **Painel Ferramentas** ao lado de Conexões.
- **Scanner de rede**: várias faixas de uma vez, portas comuns ou todas as 65.535.
- **Clique direito no espaço vazio** da coluna esquerda: nova conexão ou nova pasta.
- **Corrigido**: o botão claro/escuro volta ao seu último tema, inclusive OLED.

## 0.13.0 · Tela limpa e registro técnico

23 de dezembro de 2026

- **Registro técnico**: ações, conexões, quedas, erros e travamentos, com a hora.
- **Corrigido**: textos cortados ou sobrepostos em cerca de dez telas, tipos de entrada impossíveis de escolher em uma janela pequena, aba aberta fora da tela.

## 0.12.0 · Menos contas repetidas

23 de dezembro de 2026

- **Agrupar contas**: as entradas com a mesma conta podem compartilhá-la.
- **Restaurar um backup** da data escolhida.
- **Host de salto SSH**: passar por um servidor para alcançar os que ele esconde, por SSH, RDP ou web.
- **Digitação em grupo**: o mesmo comando enviado a várias sessões SSH.
- **Corrigido**: menu do clique direito escondido atrás de uma área de trabalho RDP, suspensão que ocorria apesar da opção.

## 0.11.0 · Menos abas mortas

23 de dezembro de 2026

- **A aba se fecha** quando você sai da sessão, em RDP e SSH.
- **Reconexão automática** após uma queda de rede, no máximo cinco tentativas.
- **VPN do cliente**: aberta antes da conexão, encerrada após a última sessão.
- **Status em tempo real**: um ponto em cada entrada diz se o servidor responde.
- **Comparar duas varreduras** de rede, com exportação CSV.
- **Cofre**: bloqueado junto com o Windows, com prazo ajustável.
- **Animações** curtas, que podem ser desligadas.

## 0.10.0 · Hipervisores e wiki

23 de dezembro de 2026

- **Proxmox, vCenter e ESXi**: lista das máquinas, console, início, parada e snapshots.
- **Wiki**: F1 abre a ajuda ilustrada, sem conexão com a Internet.
- **Certificado das páginas web**: uma opção por entrada evita o aviso de uma iLO ou iDRAC.

## 0.9.0 · Uma conta por cliente

22 de dezembro de 2026

- **Contas compartilhadas**: uma senha alterada uma única vez para várias entradas.
- **Configurações da pasta**: conta, domínio, gateway e opções RDP usados por suas entradas.
- **Registro de conexões**: quem, quando e por quanto tempo, com exportação CSV.
- **Comandos SSH**: um botão por comando acima do terminal.
- **Análise de senhas**: fracas, ou sem alteração há mais de um ano.
- **Removido**: o aviso de atualização da 0.8, que voltou de outra forma na 0.17.

## 0.8.0 · Aviso de atualização

22 de dezembro de 2026

- **Aviso de atualização** no canto inferior esquerdo, ao lado do número da versão.

## 0.7.0 · Grupos de abertura

22 de dezembro de 2026

- **Primeiro início**: uma página apresenta o Hublot e um assistente traz as entradas do Remote Desktop Manager.
- **Grupos de abertura**: todas as entradas de um atendimento abertas de uma só vez.
- **Modelos** do multi-ping e do scanner, para repetir uma verificação com um clique.
- **Benchmark explicado**, e cinco otimizações à escolha.
- **Configurações** organizadas por categorias, Ferramentas de rede redesenhadas, versão exibida no canto inferior esquerdo.
- **Corrigido**: coluna esquerda que se movia sozinha, temperatura ausente da barra inferior.

## 0.6.0 · iLO, iDRAC e revisão completa

22 de dezembro de 2026

- **iLO e iDRAC**: abertas em uma aba, com as credenciais preenchidas.
- **Navegador por entrada web**: Hublot, o do Windows, Chrome, Edge ou Firefox.
- **Mais rápido**: com 5.000 entradas, uma imagem é desenhada em 0,8 ms em vez de 61,6 ms.
- **Corrigido**: renomear com F2, atalhos do terminal e do VNC, senha copiada mantida no histórico do Windows, backups parados com a janela minimizada.

## 0.5.0 · Nenhum outro programa necessário

22 de dezembro de 2026

- **SSH integrado**, com a impressão digital do servidor conferida antes de qualquer senha.
- **Arquivos SFTP** ao lado do terminal.
- **VNC e PowerShell remoto** em uma aba.
- **Senhas do RDM** recuperadas para o cofre, no mesmo PC.
- **Uma única aba por entrada**: um clique mostra a entrada, um duplo clique abre a sessão.
- **Removido**: os atalhos para PuTTY, WinSCP, MobaXterm e as outras ferramentas externas.

## 0.4.0 · As sessões dentro da janela

22 de dezembro de 2026

- **RDP e SSH em uma aba**, com áreas lado a lado.
- **Navegador integrado** para as páginas web.
- **Bitwarden**: credenciais das entradas e preenchimento das páginas.
- **Backups agendados** para várias pastas, com verificação.
- **Arquivos RDP** importados e exportados sem perda.
- **Onze temas**, ícone e cor por entrada e por pasta.
- **Impedir a suspensão** enquanto o Hublot estiver aberto.

## 0.3.0 · Opções RDP e ferramentas de rede

21 de dezembro de 2026

- **Opções RDP completas**: tela, recursos locais, programas, gateway.
- **Multi-ping**: estatísticas, curvas e exportação CSV.
- **Scanner de rede**: nome, endereço MAC, fabricante e portas abertas.
- **Benchmark** do PC, com seis testes e uma pontuação.

## 0.2.0 · O Relais vira Hublot

21 de dezembro de 2026

- **Novo nome**, novo logotipo, temas claro e escuro.
- **Interface com abas**: árvore, favoritos, recentes e paleta Ctrl+K.
- **Importação do Remote Desktop Manager**, com prévia e duplicatas.
- **Barra inferior**: processador, memória, disco e rede.
- **Segurança**: área de transferência apagada após 30 segundos, endereços conferidos antes de cada abertura.

## 0.1.0 · O ponto de partida

21 de dezembro de 2026

- **Relais**, o primeiro nome do Hublot: um único exe, sem instalação nem direitos de administrador.
- **Caderno de conexões**: RDP, SSH, VNC, web e PowerShell, organizadas em pastas, com busca e favoritos.
- **Cofre criptografado** por uma senha mestra, em um arquivo ao lado do exe.
- **Primeiras ferramentas**: ping, portas, DNS, Wake-on-LAN, sub-rede e gerador de senhas.
