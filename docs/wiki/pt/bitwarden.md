# Bitwarden

O Hublot pode pegar as credenciais no seu cofre do Bitwarden, com o programa oficial `bw`.

## Preparação

1. Instale a CLI do Bitwarden (`bw.exe`).
2. Conecte sua conta uma vez, em um terminal: `bw login`.
3. Em **Configurações › Senhas › Bitwarden**, indique o `bw.exe` se ele não for encontrado sozinho e depois use **Desbloquear…**.
4. Em uma entrada, escolha o item a vincular.

## O que o item vinculado fornece

| Tipo de entrada | Efeito |
|---|---|
| RDP, SSH, VNC | Usuário e senha na conexão, antes do cofre do Hublot |
| Proxmox, vCenter | Usuário e senha do hipervisor |
| Web, iLO, iDRAC | Preenchimento, se o endereço da página corresponder a um URI do item |
| PowerShell | Usuário; a senha é copiada por 30 segundos |

## Segurança

- A senha mestra do Bitwarden e a chave de sessão ficam na memória. Nunca vão para o disco nem para uma linha de comando.
- O bloqueio é automático após o tempo escolhido. `0` o desativa.
- A entrada guarda apenas o identificador do item, nunca o conteúdo.
