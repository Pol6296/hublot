# Proxmox

Uma entrada Proxmox abre a lista das máquinas virtuais e dos contêineres do servidor ou do cluster, sem passar pelo navegador.

![As máquinas de um cluster Proxmox](../img/pt/proxmox.png)

## Criar a entrada

1. **+ Nova › Proxmox**.
2. Host: o endereço de um nó. A porta 8006 é adicionada se você não informar uma.
3. Usuário: com o domínio, como `root@pam`. Sem domínio, `@pam` é usado.
4. Senha: salva no cofre ou vinculada ao Bitwarden.

Para um **token de API**, o usuário é `hublot@pve!nom-du-jeton` e a senha é o segredo do token. A lista e as ações funcionam, mas os consoles não: o Proxmox não aceita tokens neles. A interface web vai pedir um login.

A **autenticação em dois fatores** por código (TOTP) é pedida na aba.

## Certificado

O Proxmox costuma ter um certificado autoassinado. Nesse caso, o Hublot mostra a impressão digital SHA-256 e não envia nada antes que você o aceite. Ela é salva na entrada. Se o certificado mudar, o Hublot para e avisa você.

Para comparar, no servidor: `openssl x509 -in /etc/pve/local/pve-ssl.pem -noout -fingerprint -sha256`.

## A lista

- Ela é relida a cada 15 segundos quando a aba está visível.
- O endereço de uma VM vem do agente convidado QEMU: sem ele, fica vazio. O de um contêiner é lido diretamente.
- **Clique duplo**: abre a entrada RDP ou SSH da máquina, reconhecida pelo endereço ou pelo nome na mesma pasta.
- Uma entrada parecida, mas em outra pasta, é oferecida no clique direito, nunca aberta automaticamente: dois clientes podem ter o mesmo endereço.

## Criar as entradas

**Criar entradas…** lista as máquinas que não têm entrada. Windows é proposto em RDP, o restante em SSH. Marque, escolha a pasta e crie.

![Criação das entradas que faltam](../img/pt/creer-fiches.png)

## Console

**Console** mostra a tela da máquina, mesmo que a rede dela esteja com problema. Ele abre em navegação privada: nada fica no histórico.

## Interface web

O botão **Interface web** abre a página do Proxmox, já conectada.

## Iniciar, desligar, reiniciar

Cada ação pede confirmação, e o Hublot acompanha a operação até o fim.

- **Desligar** e **Reiniciar** passam pelo sistema da máquina.
- **Forçar desligamento** equivale a tirar da tomada. Deixe para uma máquina travada.

## Snapshots

![Os snapshots de uma máquina](../img/pt/snapshots.png)

Você pode criá-los, voltar a eles ou excluí-los. O nome começa com uma letra e só aceita letras, números, `-` e `_`.

> Um snapshot não é um backup. Restaurar apaga definitivamente tudo o que mudou desde então.

## Direitos necessários

| Para | Direitos no Proxmox |
|---|---|
| Ver a lista | `VM.Audit`, `Sys.Audit`, `Datastore.Audit` (a função `PVEAuditor` os tem) |
| Ler o endereço de uma VM | `VM.Monitor`, ou `VM.GuestAgent.Audit` a partir do Proxmox 9 |
| Abrir um console | `VM.Console` |
| Iniciar e desligar | `VM.PowerMgmt` |
| Snapshots | `VM.Snapshot` e `VM.Snapshot.Rollback` |

Com uma conta limitada à leitura, o Hublot mostra a lista e o servidor recusa o resto.

> Esta parte foi testada em servidores simulados. Faça seu primeiro teste em uma máquina sem risco. Veja [o que foi testado](fiabilite.md).
