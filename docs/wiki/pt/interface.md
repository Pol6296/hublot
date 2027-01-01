# Interface

## A janela

- **No alto**: a busca (Ctrl+K), **+ Nova**, as ferramentas de rede, o tema, o cadeado do cofre e o menu.
- **À esquerda**: os favoritos e as conexões recentes, depois a árvore de conexões. A aba **Ferramentas**, ao lado, abre as [ferramentas de rede](outils.md). Ctrl+B, ou o botão à direita do nome Hublot, a oculta e a traz de volta.
- **No centro**: as abas, onde abrem as entradas, as sessões e as ferramentas.
- **Embaixo**: um aviso se um [backup](sauvegardes.md) tiver problema, a versão e a busca de [atualização](securite.md), o número de conexões, o estado do cofre e, depois, o processador, a memória, o disco do sistema e a taxa de rede do PC.

## Buscar e abrir: a paleta

Ctrl+K abre a paleta. Digite algumas letras em ordem, sem se preocupar com acentos: `srvad` encontra `SRV-AD01`. A busca considera o nome, o endereço, a pasta, o usuário e as etiquetas.

![A paleta Ctrl+K](../img/pt/palette.png)

- **Enter** conecta, **Ctrl+Enter** abre a entrada.
- **Filtros**, na paleta e na árvore:

| Filtro | Encontra |
|---|---|
| `client:acme` | As entradas de uma pasta |
| `type:ssh` | Um tipo: rdp, ssh, web, vnc, proxmox, vcenter, veeam… |
| `name:srv` `host:10.0` `account:admin` `tag:prod` | Um campo específico |
| `state:down` | up, down, unknown, favorite, maintenance, retired, locked |

`client:acme type:ssh pare` combina dois filtros e uma busca. O mesmo filtro escrito duas vezes significa “ou”. Use aspas se o valor tiver um espaço: `client:"acme lyon"`. Os nomes em francês também funcionam: `nom:`, `hote:`, `compte:`, `etat:injoignable`.
- As ações também estão lá: digite “scanner”, “registro”, “tema” ou “wiki”.
- O menu ≡, no canto superior direito, também abre este wiki e, logo abaixo, as **Notas de versão**: o que cada versão mudou, desde a primeira.

## Três layouts para a coluna da esquerda

**Configurações › Aparência › Coluna esquerda**. A escolha vale na hora e continua na próxima inicialização.

![Os três layouts: Clássico, Compacto e Confortável](../img/pt/colonnes.png)

| Layout | Para quê |
|---|---|
| Clássico | Uma linha por entrada. As pastas dos clientes se destacam, linhas ligam as subpastas. É a escolha inicial |
| Compacto | O máximo de entradas na tela: linhas apertadas, número de entradas ao lado do nome, pastas sem ícone |
| Confortável | Duas linhas por entrada, com o tipo e o endereço, e um botão para conectar na linha escolhida ou sob o mouse |

Favoritos, pastas, busca, clique direito e atalhos são iguais em todos.

## Ver o que está aberto

| Marca | Significado |
|---|---|
| Janelinha vazia | A entrada está aberta em uma aba |
| Janelinha cheia e barra à esquerda | É a aba exibida no momento |
| Um número ao lado | O número de abas abertas dessa entrada |
| Fundo colorido | A entrada selecionada |
| Contorno | A linha que está com o teclado |

Uma pasta recolhida também mostra se uma das entradas dela está aberta. Deixe o mouse sobre uma linha para ler o nome completo, a pasta e o estado.

> “Aberta em uma aba” não quer dizer “conectada”: a aba pode mostrar a entrada, ou uma sessão interrompida. O ponto e a cruz do [status em tempo real](clients.md) falam do servidor, não das suas abas.

## A árvore

- **Um clique** mostra a entrada, **um clique duplo** conecta. **Ctrl+clique** ou um clique com o botão do meio abre mais uma aba.
- **Arraste uma entrada, uma pasta ou um grupo**: um traço mostra onde o item vai ficar, acima ou abaixo de uma linha. Solto no meio de uma pasta, ele vai para dentro. Uma entrada solta sobre um grupo de abertura é adicionada a ele. Perto de uma borda, a lista rola.
- **Sem o mouse**: Alt+↑ e Alt+↓, ou **Subir** e **Descer** no clique direito. **Ordenar o conteúdo por nome**, no clique direito em uma pasta ordenada à mão, restaura a ordem automática.
- **Várias entradas de uma vez**: clique na primeira e depois na última com **Shift**. **Ctrl+Shift+clique** adiciona ou remove uma única entrada. Arraste-as juntas, ou clique direito para abri-las, [editá-las juntas](fiches.md), movê-las, adicioná-las a um grupo ou excluí-las. Esc cancela a seleção.
- O campo **Filtrar** mantém apenas as entradas correspondentes. As duas setas expandem ou recolhem tudo.
- **Clique direito em uma entrada**: conectar, abrir externamente, editar, renomear, duplicar, favoritos, copiar o host ou a senha, [diagnosticar](diagnostic.md), exportar para .rdp, adicionar a um grupo, mover, excluir.
- **Clique direito em uma pasta**: nova conexão, nova subpasta, novo grupo de abertura, configurações da pasta, renomear, ícone e cor, subir ou descer, excluir.
- **Clique direito no vazio**: nova conexão ou nova pasta, mesmo com o caderno vazio.
- **Desfazer uma exclusão**: pela notificação, com Ctrl+Z ou com um clique do botão direito no vazio. Entradas, grupos, configurações e senhas voltam ao lugar, até a próxima exclusão ou até fechar o Hublot.

> **Excluir a pasta e o conteúdo…** também apaga as subpastas, as entradas e as senhas salvas delas. O Hublot mostra antes a lista e avisa se uma entrada serve de host de salto SSH ou se há uma sessão aberta. Ctrl+Z desfaz até a próxima exclusão ou até fechar o Hublot; depois disso, só um [backup](sauvegardes.md) permite voltar atrás.

Enquanto um filtro está ativo, a ordem não muda: parte das linhas está oculta.

![Excluir uma pasta: a lista do que será apagado](../img/pt/supprimer-dossier.png)

## Várias sessões lado a lado

Arraste uma aba para uma borda da área central: uma nova área é criada. As áreas se encaixam umas nas outras, e os divisores são movidos com o mouse. Cada área mantém o próprio teclado.

Os painéis da esquerda são movidos da mesma forma. Fechar um painel o oculta; **menu › Layout** o exibe de novo. O layout é salvo em `layout.json` e restaurado na inicialização. Uma sessão volta como entrada: nada se conecta sozinho.

Fechar a aba de uma sessão conectada (RDP, SSH, VNC, PowerShell), ou o Hublot com sessões abertas, pede confirmação. Ela pode ser desativada em **Configurações › Conexões › Sessões**.

**Menu › Layout › Redefinir layout** devolve tudo ao lugar original.

## Modo discreto

O olho riscado, no canto superior direito, cobre com uma faixa os nomes de clientes e servidores, os endereços IP, os domínios e os contatos, por exemplo ao compartilhar a tela. Outro clique mostra tudo de novo. Ele está sempre desativado quando o Hublot inicia.

![O modo discreto](../img/pt/discret.png)

> Uma área de trabalho RDP ou VNC e uma página web continuam visíveis, assim como um nome que não está no seu caderno. Uma pasta com um nome comum, como “Cliente” ou “Servidores”, não é coberta. Confira a tela antes de compartilhar.

## Temperatura do processador

Muitos PCs não a informam sem direitos de administrador. O Hublot mostra então a do chip gráfico, e avisa isso quando o mouse passa sobre ela.
