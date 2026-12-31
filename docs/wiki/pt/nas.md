# NAS Synology e QNAP

Uma entrada **Synology** ou **QNAP** abre a interface do NAS em uma aba e faz o login sozinha.

> Esta parte foi testada em páginas de login simuladas, ainda não em um NAS de verdade. Veja [o que foi testado](fiabilite.md).

## Criar a entrada

1. **+ Nova › Synology** ou **QNAP**.
2. Host: o endereço do NAS. Sem porta, o Hublot usa `https` e a porta 5001 para Synology, 443 para QNAP. Caso contrário, escreva o endereço inteiro, como `http://nas.lan:5000` ou `http://nas.lan:8080`.
3. Usuário e senha: no cofre ou vinculados ao Bitwarden.

## O login em duas páginas

O NAS pede o nome de usuário e, na página seguinte, a senha. O Hublot preenche o usuário, avança, espera o campo da senha, preenche e confirma.

- A senha é enviada apenas **uma vez por aba**. Um NAS bloqueia seu endereço depois de várias recusas.
- Se ela for recusada, ou depois de um logout, corrija a entrada e clique em **Preencher**.
- Um código de autenticação em dois fatores ainda precisa ser digitado por você.
- Nada é preenchido se a página não estiver no endereço da entrada.

## Sua conexão não é particular

Um NAS costuma ter um certificado autoassinado. Veja [Páginas web](web.md) para não exibir mais esse aviso.
