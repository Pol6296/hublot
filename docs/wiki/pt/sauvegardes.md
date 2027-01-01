# Backups

**Configurações › Backups** copia seus dados para uma ou várias pastas: outro disco, compartilhamento, OneDrive, Google Drive.

![As configurações dos backups](../img/pt/sauvegardes.png)

## Configurações de um destino

- **Agendamento**: todo dia em um horário fixo, ou em intervalos regulares.
- **Retenção**: o número de cópias mantidas. As mais antigas são excluídas, e somente as criadas pelo Hublot.
- **Fazer backup agora** faz uma cópia na hora.
- O último sucesso ou erro é exibido. Uma falha também dispara uma notificação.

Os agendamentos são verificados a cada 30 segundos, enquanto o Hublot estiver aberto. Um backup perdido é feito na próxima inicialização. Um backup com falha é tentado de novo depois de 30 minutos.

## Saber se seus backups estão bons

A **barra inferior** avisa quando nenhum backup está agendado, ou quando o último está faltando, falha, é antigo demais ou está danificado. Um clique abre esta página.

O Hublot relê a última cópia de cada destino depois de fazê-la, na inicialização e depois a cada 12 horas: arquivos presentes, conteúdo idêntico ao original, caderno legível, cofre reconhecido. A linha **Verificação** mostra o resultado. **Verificar** repete essa checagem.

As **20 últimas tentativas** de cada destino são guardadas, com o motivo de cada falha.

| | O que isso prova |
|---|---|
| Verificação da cópia | Os arquivos estão lá, intactos e legíveis |
| Teste de restauração | O caderno é relido por inteiro e o cofre abre com sua senha mestra |

Só o teste prova que você conseguirá voltar atrás. O Hublot mostra a data do último teste completo e sugere refazê-lo depois de 90 dias.

> Os backups anteriores à versão 0.15 não têm hashes. O Hublot verifica que podem ser lidos, sem poder dizer se algum byte mudou.

## Conteúdo

Cada cópia é uma pasta `hublot-YYYYMMDD-HHMMSS` com o caderno, o cofre sempre criptografado, o registro de conexões, as varreduras salvas, os ícones importados e o hash SHA-256 de cada arquivo. Se o [caderno estiver criptografado](securite.md), a cópia dele também está. Ela é gravada com um nome temporário, verificada e depois renomeada. A página de configurações lembra o que é criptografado e o que não é.

Não são copiados: o registro técnico, o layout dos painéis e os logins mantidos pelas páginas web.

## Cópias antigas do caderno

O Hublot copia o caderno antes de cada mudança de formato, ao lado do exe (`data.json.vN.bak`). Depois de uma atualização, ele oferece uma vez excluir as mais antigas. **Configurações › Backups › Cópias antigas do caderno** faz isso quando você quiser.

![A lista das cópias a excluir](../img/pt/copies.png)

As **duas mais recentes** sempre ficam, assim como a que permite voltar à versão anterior. Nada é excluído sem a sua autorização. Uma cópia de um formato mais recente que o do seu Hublot nunca é oferecida.

## Restaurar

**Configurações › Backups › Restaurar um backup…** devolve o caderno e o cofre a uma data passada.

![A lista dos backups que podem ser restaurados](../img/pt/restaurer.png)

1. Feche suas sessões e escolha uma data na lista. **Escolher pasta…** serve para outro disco, ou se o caderno estiver ilegível.
2. **Fazer um teste** lê tudo, sem substituir nada. Com a senha mestra daquele dia, também abre o cofre do backup. Sem ela, ele avisa.
3. **Continuar**, leia o que vai mudar e depois **Restaurar**.
4. Abra o cofre com a senha mestra **do dia do backup**.

- O estado atual é antes copiado para `avant-restauration/`, ao lado do `hublot.exe`. Ele aparece na mesma lista, para voltar atrás. As cinco últimas cópias são mantidas.
- Um backup danificado ou incompleto é marcado como **inutilizável** e não pode ser escolhido.
- Se a gravação falhar no meio, o estado anterior é reposto.
- Um backup feito antes de criptografar o caderno o deixa de novo sem criptografia. O Hublot avisa você.
- O registro de conexões e os destinos de backup continuam os de hoje.
- Um backup feito por uma versão mais recente do Hublot é recusado.

## À mão

Se o Hublot não iniciar mais, feche-o, guarde uma cópia da pasta e depois copie `data.json`, `vault.bin`, `journal.jsonl`, `scans.json` e `icons/` do backup para junto do `hublot.exe`.
