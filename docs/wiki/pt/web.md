# Páginas web, iLO e iDRAC

## Página web

A página abre em uma aba, com o WebView2, o mecanismo do Edge fornecido pelo Windows. Os botões permitem voltar, recarregar, preencher as credenciais ou abrir a página no navegador.

Os cookies e o cache ficam em `webview/`, ao lado do `hublot.exe`. Por isso uma sessão web continua aberta de uma vez para a outra.

## Preenchimento automático

O Hublot preenche a página com o item vinculado do [Bitwarden](bitwarden.md) ou, se não houver, com a senha da entrada. Ele só faz isso se:

- a página estiver no endereço da entrada: mesmo protocolo, mesmo host, mesma porta. A passagem de `http` para `https` no mesmo host é aceita;
- os campos estiverem vazios;
- for uma página de login, com um único campo de senha.

O Hublot preenche, mas é você quem confirma, exceto em um [NAS](nas.md), onde ele faz o login até o fim. O botão **Preencher** repete a operação.

## Sua conexão não é particular

Esse aviso aparece quando o Windows não reconhece o certificado do site. É comum em iLO, iDRAC, roteadores e impressoras, cujo certificado é autoassinado.

Para não vê-lo mais, abra a entrada com **Editar** e marque **Certificado › Abrir sem o aviso**. A opção vem desativada e é ajustada entrada por entrada.

- O Hublot lê o certificado do site a cada abertura e aceita somente esse. Outro site com um certificado inválido continua bloqueado.
- A página tem o próprio perfil em `webview/cert-…`: é preciso fazer login nela uma primeira vez.
- Um navegador externo continua mostrando o aviso.

> A identidade do site deixa de ser verificada: alguém que desvie a rede poderia receber a senha preenchida. Reserve a opção para uma rede confiável ou uma VPN.

## Fim do certificado

O Hublot avisa quando o certificado de uma página `https` expira em menos de 30 dias ou já expirou: no máximo uma vez por dia. A data também aparece na entrada e na [visão geral](tableau.md).

- Ele a lê quando a página abre em uma aba, e uma vez por dia para as entradas que respondem ao [status em tempo real](clients.md).
- A conexão é cortada assim que o certificado é recebido: nenhuma página é pedida, nenhuma credencial é enviada.
- Uma página aberta atrás de um servidor SSH não é acompanhada.

## Atrás de outro servidor

Escolha um servidor SSH em **Conectar via**: a página abre como se fosse a partir desse servidor, veja [SSH](ssh.md). Ela tem o próprio perfil em `webview/via-…`: é preciso fazer login nela uma primeira vez.

## iLO e iDRAC

Esses dois tipos abrem a página de uma placa de gerenciamento HPE ou Dell. Formulários que aparecem tarde ou dentro de um quadro são aguardados por 20 segundos.

## Integridade do servidor

![A integridade de um servidor, lida pela placa iLO](../img/pt/sante.png)

**Integridade**, na entrada ou no clique direito, lê o estado do servidor na placa: discos, RAID, fontes de alimentação, ventoinhas, temperaturas e memória, com o modelo, o número de série e o firmware. Os problemas ficam sempre no alto.

- A leitura é feita **quando você pede**, nunca sozinha. **Ler novamente** a atualiza. A [visão geral](tableau.md) guarda o último resultado.
- O Hublot só lê: não altera nada e, no final, encerra a sessão dele na placa.
- “Não informado” quer dizer que a placa não respondeu nada sobre isso. Não é uma falha.
- Na primeira vez, o Hublot mostra a impressão digital do certificado e não envia nada antes da sua autorização.
- Uma senha recusada nunca é reenviada sozinha.
- É preciso ter a interface **Redfish**, em HTTPS: iLO 4, 5 ou 6, iDRAC 8 ou 9. Uma iLO 3 ou uma iDRAC 7 antiga não a tem.

> Testado somente com placas **simuladas**, veja [O que foi testado](fiabilite.md).

## Escolher o navegador

Na entrada, **Navegador** oferece Hublot, Padrão do Windows, Chrome, Edge ou Firefox. Fora do Hublot, o preenchimento não é possível: a senha é copiada por 30 segundos para você colar.
