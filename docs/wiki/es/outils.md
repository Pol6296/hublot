# Herramientas de red

La pestaña **Herramientas**, junto a **Conexiones** en la barra izquierda, ofrece todas las herramientas con un clic. El botón a la derecha de **+ Nueva** abre su página. Si el panel **Herramientas** está a la vista, la página no repite su menú. Están integradas en Hublot y no requieren derechos de administrador, salvo para aplicar un perfil de red.

![El panel Herramientas](../img/es/volet-outils.png)

![Las herramientas de red](../img/es/outils.png)

| Herramienta | Qué hace |
|---|---|
| Ping | Envía cuatro pings y muestra los tiempos de respuesta |
| Traceroute | Muestra los routers que se atraviesan hasta un host, salto a salto |
| Puertos | Comprueba puertos TCP. Escribe `22, 80, 443-445` |
| DNS | Da las direcciones IP que hay detrás de un nombre |
| Wake-on-LAN | Enciende una máquina a partir de su dirección MAC |
| Subred | Calcula la máscara, el rango, la difusión y el número de hosts |
| Perfiles de red | Cambia la dirección, la puerta de enlace y los DNS de un adaptador con un clic |
| Contraseña | Genera una contraseña aleatoria, sin guardarla |

- **Puerto gris**: cerrado o filtrado por un firewall. Hublot no puede distinguirlos.
- **Wake-on-LAN**: la máquina debe permitirlo en su BIOS y en su adaptador de red. La dirección de difusión `255.255.255.255` no sale de la red local.

Dos herramientas más completas se abren en el mismo sitio: el [multi-ping](multiping.md) y el [escáner de red](scanner.md).

## Traceroute

Para saber **dónde** se pierde una conexión entre tu PC y un servidor.

![La ruta hacia un servidor, salto a salto](../img/es/route.png)

Escribe un host y haz clic en **Trazar la ruta**. El mismo botón está en la ficha y en el [diagnóstico](diagnostic.md). Hublot hace tres intentos por salto, 30 saltos como máximo, en IPv4 o en IPv6. **Detener** lo interrumpe al momento.

- **«no responde»**: ese router ignora la petición, algo habitual. La medición continúa y solo el último salto cuenta de verdad.
- **Bucle de enrutamiento**: dos routers se devuelven los paquetes. Debe resolverlo quien los gestiona.
- **Destino no alcanzado**: quizá el servidor ignore el ping. Prueba sus puertos.
- **Exportar (CSV)** o **Copiar** conservan la tabla para un ticket.

## Perfiles de red

Un perfil guarda ajustes de adaptador de red: dirección automática (DHCP) o fija, máscara, puerta de enlace y DNS. Solo en IPv4.

![Los perfiles de red](../img/es/profils-reseau.png)

Elige el adaptador arriba: ves lo que está usando en este momento. Solo aparecen los adaptadores Ethernet y Wi-Fi activos. Una VPN aparece a veces como un adaptador Ethernet: deja que la configure su programa.

**Crear un perfil**

1. Haz clic en **Nuevo perfil** y ponle un nombre.
2. Elige **Dirección automática (DHCP)** o **Dirección fija** y rellena los campos. La máscara se escribe `255.255.255.0`, `/24` o `24`. **Partir de la configuración actual** recoge los ajustes del adaptador elegido.
3. Haz clic en **Guardar**. El adaptador todavía no cambia.

Se incluyen tres perfiles: **DHCP**, **DHCP + DNS de Google** y **DHCP + DNS de Cloudflare**. No se pueden modificar, pero sí duplicar.

**Aplicar un perfil**

Haz clic en **Aplicar** junto al perfil. Hublot muestra el antes y el después y espera tu confirmación. Las sesiones abiertas y la VPN pueden cortarse.

Después, Windows pide la autorización de un administrador. En una cuenta sin permisos hay que introducir una cuenta de administrador. El propio Hublot sigue sin permisos. Si lo rechazas, no cambia nada.

Hublot vuelve a leer el adaptador y solo anuncia que ha funcionado si tiene de verdad los ajustes pedidos. Si falla, repone la configuración anterior y te dice qué lo ha impedido.

**Restaurar**

**Restaurar la configuración anterior** repone los ajustes que tenía el adaptador antes del último perfil, con la misma confirmación. Si el adaptador tiene ajustes que Hublot no sabrá reponer, te avisa antes de aplicar.
