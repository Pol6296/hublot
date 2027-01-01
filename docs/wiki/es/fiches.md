# Fichas

Una ficha describe una conexión. **+ Nueva** ofrece dieciséis tipos: RDP, SSH, VNC, [Telnet, Puerto serie](telnet.md), PowerShell, [OpenVPN](openvpn.md), Web, iLO, iDRAC, Proxmox, vCenter, [Hyper-V](hyperv.md), Veeam, Synology y QNAP.

![El editor de una ficha](../img/es/editeur.png)

## Campos principales

| Campo | Qué saber |
|---|---|
| Nombre | Obligatorio. Se muestra en el árbol y en la pestaña |
| Host | Nombre DNS, dirección IPv4 o IPv6, o dirección web |
| Puerto | Se rellena según el tipo: RDP 3389, SSH 22, VNC 5900, Web 443, PowerShell 5985 |
| Carpeta | `/` separa los niveles, por ejemplo `Clients/Acme` |
| Usuario y dominio | Si están vacíos, pueden venir de la carpeta o de una cuenta compartida |
| Credenciales | Ver más abajo |
| Apertura | Integrada (pestaña de Hublot) o Externa (programa de Windows) |

## Credenciales

- **Contraseña guardada**: cifrada en la [bóveda](coffre.md).
- **Pedir siempre la contraseña**: no se guarda nada.
- **Ninguno**: Hublot no aporta nada.
- **Cuenta compartida**: la elegida en la lista, consulta [Clientes y carpetas](clients.md).
- **Bitwarden**: el elemento vinculado tiene prioridad sobre la bóveda, consulta [Bitwarden](bitwarden.md).

El editor da una **puntuación** a la contraseña, de 0 a 4 (débil, media o fuerte), estima el tiempo necesario para adivinarla y propone mejoras. La puntuación solo depende de esta contraseña. Todo ocurre en este PC, sin red, consulta [Bóveda e informe](coffre.md).

## Organización

- **Etiquetas**: palabras separadas por comas, que la búsqueda encuentra.
- **Estado**: Normal, En mantenimiento, Fuera de servicio o Bloqueado, con un mensaje. «Bloqueado» impide la conexión.
- **Fecha de caducidad**: `AAAA-MM-DD`. Una ficha caducada muestra una advertencia antes de conectar.
- **Prioridad**: las más altas primero, en una carpeta que no hayas ordenado a mano.
- **Título de la pestaña**: sustituye al nombre en la pestaña.

## Cambiar varias fichas

Elige fichas en la columna izquierda, con Mayús o Ctrl+Mayús, y después clic derecho › **Cambiar las … conexiones…**. Un clic derecho en una carpeta lo ofrece para todo su contenido.

![La ventana de cambio en grupo](../img/es/plusieurs.png)

1. Marca solo lo que deba cambiar. El resto no se toca.
2. **Vista previa** muestra cada ficha, el valor anterior y el nuevo. Las fichas que no admiten un ajuste se dejan como están, con el motivo.
3. **Aplicar** lo guarda todo de una vez: o se aplica todo, o no cambia nada.

**Deshacer el cambio** lo restaura todo, contraseñas incluidas, mientras Hublot siga abierto y ninguna de estas fichas haya cambiado desde entonces. También lo encuentras con Ctrl+K.

## Logotipo, icono y color

Cada ficha lleva el logotipo de su tipo: Windows para RDP, SSH, VNC, PowerShell, iLO, iDRAC, Proxmox, vCenter, ESXi, Veeam, Synology, QNAP u OpenVPN. Un RDP a una consola **Hyper-V**, o cuyo nombre contenga «Hyper-V», toma el logotipo de Hyper-V.

Una ficha **Web** corriente toma el del fabricante nombrado en su título: «FortiGate Lyon», «Aruba Central», «Sophos siège» o «UniFi». Una dirección en el puerto 4444, el de la consola de Sophos, toma el logotipo de Sophos. Si no, es un globo.

Para cambiarlo: **Editar**, pestaña **Interfaz**. Los demás logotipos están debajo de los iconos. La primera casilla vuelve al logotipo automático. Las carpetas pueden usar los mismos logotipos.

Aruba, HPE, vCenter, ESXi, Hyper-V, SSH, VNC, iLO y Sophos tienen un símbolo **dibujado para Hublot**, porque su logotipo oficial no se puede redistribuir libremente. Los demás vienen de Simple Icons. Todos están dentro del exe: no se descarga nada.

![La elección de un icono o de un logotipo](../img/es/logos.png)

Elige un icono del juego integrado o importa una imagen PNG, SVG o ICO de 2 MiB como máximo. Se copia en `icons/`, junto a `hublot.exe`. El color se toma de la paleta o a tu gusto. Las carpetas tienen los mismos ajustes, con un clic derecho.

## Rendimiento del servidor

La ficha de un servidor RDP, PowerShell o SSH muestra su procesador, su memoria, su disco más lleno y su red. **Detalles técnicos** añade los programas más activos, la actividad de los discos, las tarjetas de red y la versión exacta del sistema.

![El rendimiento de un servidor, en su ficha](../img/es/performances.png)

- Windows se lee por WMI: hace falta una cuenta de **administrador** del servidor y la regla «Instrumental de administración de Windows (WMI)» abierta en su cortafuegos. Linux se lee por SSH, con la cuenta de la ficha; abre una sesión una vez para aceptar la clave del servidor.
- No se instala nada en el servidor. Se lee cada 3 segundos, **solo mientras la ficha está en pantalla**.
- Una cuenta rechazada nunca se vuelve a enviar sola: **Leer el rendimiento** lo intenta de nuevo.
- Detrás de una VPN, los datos llegan cuando una sesión la usa. A través de un host de salto SSH solo se lee Linux. A través de una puerta de enlace RDP, nada.
- **Ajustes › Conexiones** permite leer solo con un clic.

> Probado solo en este PC y con servidores simulados, consulta [Qué se ha probado](fiabilite.md).

## Ver la contraseña

**Mostrar**, junto a la contraseña, la enseña en claro en la ficha o en el editor. Con la bóveda bloqueada, Hublot pide primero la contraseña maestra.

- Se oculta sola al cabo de 30 segundos, cuando se bloquea la bóveda, o con **Ocultar**.
- Una ficha que usa una cuenta compartida muestra la de la cuenta.
- Para usarla en otro sitio, mejor **Copiar la contraseña**: lo que seleccionas a mano en el editor entra en el historial de Windows.

## Contraseñas anteriores

Cuando cambia una contraseña, la bóveda conserva las cinco anteriores, con la fecha del cambio. **… anteriores**, junto a la contraseña, las muestra: puedes ver o copiar una, o **Borrar todo…**. Al eliminar la ficha también se borran.

## Contraseña copiada

**Copiar la contraseña** la pone en el portapapeles durante 30 segundos. No entra en el historial de Windows (Win+V) ni en su sincronización.
