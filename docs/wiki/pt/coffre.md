# Cofre e senhas

O cofre criptografa todas as suas senhas no `vault.bin`, com uma **senha mestra** que só você conhece.

![Criação do cofre](../img/pt/coffre.png)

> Sem a senha mestra, as senhas são irrecuperáveis. Não existe nenhuma porta dos fundos.

## No dia a dia

- O Hublot pede a senha mestra na primeira conexão que precisar dela, ou já ao iniciar se a opção “apenas ao iniciar” estiver marcada.
- O cofre é bloqueado sozinho após **3 horas** sem atividade, quando você bloqueia o Windows, ou na hora com Ctrl+L ou o cadeado.
- Em **Configurações › Senhas**, um controle deslizante ajusta esse tempo, de 5 minutos a 8 horas. A opção **Pedir a senha mestra apenas ao iniciar** o substitui.
- **Apenas ao iniciar**: essa opção mantém o cofre aberto até o Hublot ser fechado, mesmo com o Windows bloqueado. Bloqueie-o com Ctrl+L se for deixar o PC com alguém.
- **Mostrar** exibe a senha de uma entrada por 30 segundos, veja [Entradas](fiches.md).
- O cofre também guarda as cinco senhas anteriores de cada entrada e de cada conta, criptografadas da mesma forma, veja [Entradas](fiches.md).
- O bloqueio apaga as senhas da memória. As sessões abertas continuam; para abrir outra, ou restabelecer uma sessão interrompida, o Hublot pede a senha mestra de novo.
- **Menu › Alterar senha mestra…** recriptografa o cofre inteiro.

## Abrir com o Windows Hello

**Configurações › Senhas › Windows Hello › Ativar…** Sua impressão digital, seu rosto ou seu PIN do Windows passa então a abrir o cofre. É opcional e vem desativado.

![A ativação do Windows Hello](../img/pt/hello.png)

> **Nunca testado em um PC real**, só em simulação. Guarde bem sua senha mestra: ela sempre abre o cofre.

- O Hublot pede a senha mestra para ativar a opção, e depois o Windows pede que você confirme duas ou três vezes.
- A janela do cofre passa a mostrar um botão **Windows Hello**. Se ele for cancelado, estiver bloqueado ou falhar, você pode digitar a senha mestra.
- A opção se desativa sozinha quando você altera a senha mestra ou restaura um backup. Ela não acompanha o Hublot para outro PC.
- **Desativar**, no mesmo lugar, apaga o `hello.bin` e a chave guardada pelo Windows.

O que isso muda na segurança: veja [Arquivos e segurança](securite.md).

## Criptografia

| Item | Escolha |
|---|---|
| Chave | Argon2id, 64 MiB de memória, 3 passagens, sal de 16 bytes |
| Criptografia | XChaCha20-Poly1305, novo nonce de 24 bytes a cada gravação |
| Gravação | Arquivo temporário e depois substituição: uma interrupção não deixa um cofre danificado |

Uma senha errada e um arquivo adulterado dão o mesmo erro: a criptografia não permite distingui-los.

## Análise de senhas

**Menu › Análise de senhas** examina o cofre inteiro neste PC. Cada senha recebe uma pontuação de 0 a 4, por si só: **Fraca** (0 ou 1), **Média** (2) ou **Forte** (3 ou 4). As que não mudam há mais de um ano também são sinalizadas.

![A análise de senhas](../img/pt/bilan.png)

A pontuação estima quantas tentativas são necessárias para adivinhar a senha. Ela leva em conta o comprimento, as palavras comuns, as datas, as repetições e as sequências de teclas.

- Ela depende apenas da senha: as outras entradas não contam.
- Tudo é calculado neste PC. O Hublot não consulta nenhum serviço: ele não sabe se uma senha já vazou.
- Uma entrada sem senha no cofre não tem pontuação. Com o cofre bloqueado, nada é exibido.

Um clique em uma linha abre a entrada ou a conta a corrigir.
