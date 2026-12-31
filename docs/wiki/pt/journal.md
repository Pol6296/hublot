# Registros

O Hublot mantém dois registros: um das conexões e outro para entender um problema.

## Registro de conexões

**Menu › Registro de conexões** mostra quem se conectou, quando e por quanto tempo.

![O registro de conexões](../img/pt/journal.png)

- Cada linha mostra o início, a duração, a entrada, a pasta, a conta usada e o usuário do Windows.
- Filtre por pasta ou por texto. O total das durações exibidas é calculado.
- **Exportar (CSV)** salva as linhas exibidas: prático para comprovar um atendimento.
- Um clique em uma linha abre a entrada, se ela ainda existir.

Para saber:

- Uma sessão é registrada quando está de fato conectada, não quando falha.
- Uma conexão aberta fora do Hublot também é registrada, mas só a duração do `mstsc` pode ser acompanhada. As outras aparecem como “desconhecida”.
- O registro fica em `journal.jsonl`. Ele não contém nenhuma senha, mas não é criptografado.

## Registro técnico

**Menu › Registro técnico** guarda o que acontece no Hublot: suas ações, as conexões, os erros e os travamentos. É o lugar onde olhar quando algo não funciona.

![O registro técnico](../img/pt/technique.png)

- O filtro **Erros e travamentos** vai direto ao problema. **Sem os cliques** mostra o que o Hublot fez.
- A busca considera a mensagem, a data e a hora.
- Um clique em uma linha a copia. **Salvar uma cópia…** cria um arquivo de texto com as linhas exibidas.
- As linhas dele ficam em francês qualquer que seja o idioma escolhido, exceto as mensagens mostradas na tela: um registro enviado para pedir ajuda é sempre lido da mesma forma.
- Quando você fecha o Hublot, cada etapa é registrada: “Fermeture : enregistrement”, “Fermeture : onglets”… Se o Windows informar que o Hublot parou de funcionar, a última linha diz onde.
- Se o Hublot foi encerrado de forma brusca, ele avisa na inicialização seguinte, e o registro guarda a causa quando ela é conhecida.

| Tipo | O que é registrado |
|---|---|
| Ação | Clique em um botão, menu ou caixa de seleção, comando da paleta Ctrl+K |
| Info | Aba aberta ou fechada, conexão, gravação do caderno, cofre aberto ou bloqueado, backup |
| Atenção | Queda seguida de nova tentativa, cofre recusado, encerramento brusco |
| Erro | Qualquer mensagem de erro exibida na tela |
| Travamento | Erro interno do Hublot ou de um componente do Windows, com o local |

Para saber:

- O arquivo é o `hublot.log`, ao lado do `hublot.exe`. Ao chegar a 2 MB, ele vira `hublot-ancien.log` e um novo começa: no máximo 4 MB no total.
- O que você digita nunca entra nele. O que parece uma senha ou um token em uma mensagem é substituído por `***`.
- Ele contém nomes e endereços de servidores, e não é criptografado. Releia uma cópia antes de repassá-la.
- O que acontece dentro de uma sessão (comandos SSH, cliques na área de trabalho remota) não é registrado.
- Uma queda de energia ou um programa encerrado pelo Windows não deixa causa: só o encerramento brusco é sinalizado.
