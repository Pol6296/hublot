# Para começar

O Hublot organiza suas conexões remotas em uma árvore e as abre em abas. É um único arquivo, `hublot.exe`, para Windows 10 e 11: nada para instalar, sem direitos de administrador.

![Hublot: a árvore à esquerda, a entrada de um servidor à direita, o estado do PC embaixo](../img/pt/accueil.png)

## Primeira abertura

1. Coloque o `hublot.exe` em uma pasta em que você tenha permissão de gravação. O Hublot cria os arquivos dele ali.
2. Execute-o e escolha seu idioma entre os oito disponíveis. Em seguida, uma página apresenta o programa e um assistente oferece trazer suas conexões do Remote Desktop Manager (veja [Vindo do RDM](import.md)).
3. Crie sua primeira entrada com **+ Nova** ou Ctrl+N, dê a ela um nome e um endereço e clique em **Salvar**.
4. Dê um clique duplo na entrada na árvore: a sessão abre em uma aba.

![A página inicial da primeira execução](../img/pt/bienvenue.png)

## Palavras para conhecer

| Palavra | O que é |
|---|---|
| Entrada | Uma conexão: um nome, um endereço, um tipo e as configurações dela |
| Caderno | Todas as suas entradas, no `data.json` |
| Cofre | Suas senhas criptografadas, no `vault.bin` |
| Sessão | Uma conexão aberta, em uma aba |
| Pasta | Na maioria das vezes, um cliente. `Clients/Acme` cria dois níveis |
| Conta compartilhada | Um usuário e uma senha comuns a várias entradas |

## Manter atualizado

O Hublot avisa no canto inferior esquerdo quando uma nova versão é publicada e a instala se você pedir. Os detalhes estão em [Arquivos e segurança](securite.md).

## Levar o Hublot para outro lugar

Copie a pasta inteira para um pen drive ou outro PC. O cofre abre em qualquer lugar com sua senha mestra. Os detalhes de cada arquivo estão em [Arquivos e segurança](securite.md).

> Evite abrir a mesma pasta em dois PCs ao mesmo tempo: vale o último que salvar.
