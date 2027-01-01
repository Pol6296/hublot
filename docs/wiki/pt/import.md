# Vindo do RDM, mRemoteNG ou KeePass

Primeiro o Remote Desktop Manager (RDM), depois o mRemoteNG e o KeePass mais abaixo.

Vir do RDM é feito em três etapas, nesta ordem. **As senhas vêm por último, à parte.**

1. Exportar do RDM, sem criptografar o arquivo.
2. Importar este arquivo no Hublot.
3. Recuperar as senhas.

O Hublot mostra essas três etapas na primeira execução, em **menu › Migrar do RDM…**, em **menu › Importar conexões…** e em **Configurações › Senhas**. Você pode parar depois da etapa 2 e retomar mais tarde.

![As três etapas](../img/pt/migration.png)

## 1. Exportar do RDM, sem criptografar o arquivo

1. No RDM, abra **Arquivo › Exportar › Exportar cofre (.rdm)**.
2. Marque **Incluir credenciais**.
3. **Não marque “Criptografar com a chave mestra”**: o Hublot não conseguiria ler nada.

Esses nomes podem variar um pouco conforme a sua versão do RDM. Em inglês: **File › Export › Export vault (.rdm)**, **Include credentials** e **Encrypt with the master key**. **Exportar cofre (.xml)** gera o mesmo conteúdo e também serve.

O arquivo não é criptografado: exclua-o quando terminar.

## 2. Importar este arquivo no Hublot

Clique em **Tenho meu arquivo: escolher**. Nada é adicionado antes de você clicar em **Importar**.

![A prévia antes da importação](../img/pt/import.png)

Em **menu › Importar conexões…**, a prévia permite desmarcar itens, colocar tudo em uma pasta e escolher o que fazer com as duplicatas: ignorá-las, completar a entrada existente ou importar mesmo assim. Essa aba também aceita um arquivo `.csv` ou `.rdp`, o `confCons.xml` do mRemoteNG, um banco de dados KeePass `.kdbx` e a exportação JSON do Hublot.

| No RDM | No Hublot |
|---|---|
| RDP | RDP |
| SSH, PuTTY, túnel SSH | SSH |
| VNC | VNC |
| Navegador web | Web |
| PowerShell remoto | PowerShell |
| Pasta | Pasta |

Credenciais, documentos e outros tipos não têm equivalente. Eles são listados e depois deixados de lado.

No final, o Hublot diz o que falta fazer: “12 entradas importadas, 9 senhas a recuperar”.

## 3. Recuperar as senhas

É uma etapa separada: a exportação não basta, porque o RDM criptografa as senhas nela. O Hublot as pede direto ao RDM, neste PC, e as guarda no seu cofre.

Clique em **Recuperar as senhas agora**. O Hublot abre seu cofre, depois verifica este PC e diz o que falta:

| É preciso | Para instalar |
|---|---|
| Remote Desktop Manager | Execute o Hublot no PC em que você usa o RDM |
| PowerShell 7.6 ou mais recente | No Terminal: `winget install --id Microsoft.PowerShell --source winget` |
| O módulo Devolutions | No PowerShell 7: `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force` |

Instale o que falta, clique em **Verificar de novo** e depois em **Recuperar**.

As senhas passam direto do RDM para o cofre, sem arquivo intermediário. Só são completadas as entradas que não têm senha. Se várias entradas com o mesmo nome tiverem senhas diferentes, a entrada é deixada em branco e sinalizada.

Se a leitura parar no meio, o que já está no cofre continua lá. **Tentar de novo** só pede o que falta.

## Minhas senhas estão faltando

É normal logo depois da importação: falta a etapa 3.

- **O Hublot mostra “9 senhas a recuperar”**, na página inicial e na barra de status. Clique nisso e siga a etapa 3. O lembrete fica até a última senha, mesmo que você feche o Hublot.
- **Se você prefere digitá-las**: clique em **Vou digitá-las eu mesmo**. O lembrete some. Você sempre pode mudar de ideia em **Configurações › Senhas**.
- **“Este arquivo parece criptografado por inteiro”**: provavelmente foi exportado com uma chave mestra, e só o RDM sabe abri-lo. Refaça a etapa 1 deixando **Criptografar com a chave mestra** desmarcado e clique em **Escolher outro arquivo**.
- **“Esta exportação foi feita sem as credenciais”**: você pode continuar, a etapa 3 vai pedir as senhas ao RDM.
- **“Sem senha encontrada no RDM”**: nenhuma entrada do RDM tem esse nome com uma senha legível. Edite a entrada e digite a senha.
- **A mesma conta serve em todo lugar**: uma [conta compartilhada](clients.md) evita digitar a senha entrada por entrada. As entradas cobertas por ela saem do lembrete.

## Vindo do mRemoteNG

Importe direto o `confCons.xml`, em `%APPDATA%\mRemoteNG` (ou ao lado do programa, na versão portátil). O Hublot não altera esse arquivo.

| No mRemoteNG | No Hublot |
|---|---|
| RDP | RDP, com o gateway e as configurações de tela |
| SSH1, SSH2 | SSH |
| VNC, ARD | VNC |
| HTTP, HTTPS | Web |
| PowerShell | PowerShell |
| Telnet | Telnet |
| Rlogin, RAW, programa externo | Não importados, listados |

- **As senhas não são importadas**: o mRemoteNG as criptografa e o Hublot não consegue lê-las. A prévia diz quantas são. Uma [conta compartilhada](clients.md) evita digitá-las uma a uma.
- **Configurações não importadas** lista o que o Hublot não tem, como o endereço MAC ou a sessão PuTTY, com o número de conexões afetadas.
- A herança das pastas é aplicada: cada entrada recebe o valor herdado.
- Um arquivo criptografado **por inteiro** é recusado. Desative essa opção no mRemoteNG, salve, importe e depois reative-a.

## Vindo do KeePass

O Hublot lê um banco de dados `.kdbx` diretamente, sem passar por uma exportação em texto puro.

![A abertura de um banco de dados KeePass](../img/pt/keepass.png)

1. **Menu › Importar conexões…** e depois escolha seu banco de dados.
2. Digite a senha dele e, se ele tiver um, escolha o arquivo-chave. O Hublot usa os dois uma vez e não os guarda.
3. Confira a prévia e depois importe. As senhas vão para o seu cofre.

- O tipo vem do endereço: `rdp://`, `ssh://`, `https://`… Sem indicação, escolha-o em **Tipo a definir**.
- Os grupos viram pastas.
- A lixeira, o histórico, os anexos e os campos personalizados não são importados. A prévia mostra quantos são.
- Uma nota protegida no KeePass também não é importada: as notas do Hublot não ficam no cofre. Mantenha-a no KeePass.
- Uma senha que aponta para outra entrada (`{REF:…}`) fica vazia.
- Formatos aceitos: KDBX 3 e 4. Um banco de dados protegido por uma YubiKey ou criptografado em Twofish não abre.
- A abertura pode levar até um minuto se o banco de dados estiver configurado para ser lento.

## Exportar o caderno

**Menu › Exportar caderno (JSON)…** grava todas as entradas, sem nenhuma senha.
