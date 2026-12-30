# Veeam

Uma entrada Veeam mostra os jobs de backup, o último resultado deles e o estado dos repositórios, sem abrir o console do Veeam.

![Os jobs de um servidor Veeam](../img/pt/veeam.png)

> Esta parte foi testada em servidores simulados, ainda não em um servidor Veeam de verdade. Veja [o que foi testado](fiabilite.md).

## Criar a entrada

1. **+ Nova › Veeam**.
2. Host: o endereço do servidor Veeam Backup & Replication. A porta 9419, a da API dele, é adicionada se você não informar uma.
3. Usuário: uma conta do Windows que tenha uma função no Veeam, como `SERVEUR\administrateur`.
4. Senha: salva no cofre ou vinculada ao Bitwarden.

Só para consultar, a função **Veeam Backup Viewer** basta. É preciso o Veeam 11 ou mais recente e a porta 9419 aberta entre o seu PC e o servidor.

## Certificado

O Veeam costuma ter um certificado autoassinado. O Hublot mostra a impressão digital e não envia nada antes que você o aceite. Se o certificado mudar, o Hublot para e avisa você.

## O que você vê

- **Jobs**: estado, último resultado, última e próxima execução. Os jobs em execução e, depois, os com falha vêm no topo.
- **Histórico**: as 100 últimas execuções, com a mensagem do Veeam.
- **Repositórios**: espaço ocupado, em vermelho acima de 90%.

Os horários são os informados pelo servidor. A página é relida a cada 30 segundos quando a aba está visível.

## Iniciar, repetir, parar

Selecione um job. Cada ação pede confirmação.

- **Iniciar**: o job começa agora, com as configurações habituais.
- **Repetir falhas**: apenas os objetos com falha são refeitos.
- **Parar**: o Veeam termina o objeto em andamento e depois para.

## Se a conexão for recusada

A senha é enviada uma única vez, para não bloquear a conta. Corrija-a na aba e depois na entrada. Uma conta protegida pela autenticação em dois fatores do Veeam pode ser recusada: nesse caso, use uma conta de serviço.
