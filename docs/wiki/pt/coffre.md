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
- O bloqueio apaga as senhas da memória. As sessões abertas continuam; para abrir outra, ou restabelecer uma sessão interrompida, o Hublot pede a senha mestra de novo.
- **Menu › Alterar senha mestra…** recriptografa o cofre inteiro.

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
