# Clientes y carpetas

Tres funciones evitan repetir los mismos ajustes en cada servidor de un cliente.

## Cuentas compartidas

Una cuenta compartida contiene un usuario, un dominio y una contraseña. Todas las fichas que la usan la siguen: cambias la contraseña en un solo sitio.

- Créala en **Ajustes › Contraseñas › Cuentas compartidas**, o desde una ficha con **Nueva cuenta compartida…**.
- Al eliminarla también se borra su contraseña. Sus fichas vuelven a usar la suya, o la piden de nuevo.

## Agrupar las cuentas repetidas

**Ajustes › Contraseñas › Agrupar las cuentas repetidas…** busca, dentro de un mismo cliente, las fichas que se conectan con la misma cuenta. Un cliente es una carpeta de primer nivel.

![Las cuentas repetidas que se pueden agrupar](../img/es/regrouper.png)

- No hay nada marcado de antemano: eliges cada agrupación y el nombre de la cuenta.
- Una ficha sin contraseña guardada no se compara. Las vinculadas a Bitwarden o importadas de un archivo .rdp se dejan aparte.
- Cada ficha conserva su antiguo usuario y su antigua contraseña. Elimina la cuenta compartida para volver atrás.

## Ajustes de la carpeta

Clic derecho en una carpeta, **Ajustes de la carpeta…**. La cuenta, el dominio y las opciones RDP que elijas valen para sus fichas y subcarpetas.

![Los ajustes de una carpeta de cliente](../img/es/dossier.png)

Hublot completa una ficha en este orden:

1. Lo que la propia ficha indica.
2. La carpeta más cercana.
3. Las carpetas superiores, hasta la raíz.

- La **cuenta** de la carpeta sirve para las fichas RDP, SSH y PowerShell que no tienen usuario ni contraseña.
- Una **opción RDP** sigue a la carpeta mientras conserve en la ficha su valor inicial.
- Desmarca **Completar con los ajustes de la carpeta** en una ficha para excluirla.

## VPN del cliente

En **Ajustes de la carpeta…**, elige la VPN del cliente. Hublot la establece antes de abrir una ficha de la carpeta y espera 45 segundos como máximo. **Cancelar** lo detiene todo.

| Opción | Qué hay que indicar |
|---|---|
| VPN de Windows | La conexión, elegida en la lista. Conéctala una vez desde Windows guardando la contraseña |
| Otro programa | El comando de conexión y el de desconexión de Sophos, FortiClient, OpenVPN… |

- Hublot corta la VPN 5 segundos después de cerrar la última pestaña del cliente, **solo si la abrió él mismo**.
- Con otro programa, la VPN se considera establecida cuando responde el servidor de la ficha. Detrás de una puerta de enlace RDP, cuando el comando termina sin errores.
- Si el servidor ya responde antes del arranque, Hublot no lanza el otro programa y te lo dice. Comprueba entonces que estás en la red correcta: dos clientes pueden tener las mismas direcciones.
- En RDP en una pestaña, Windows te avisa si no puede verificar la identidad del servidor. El nivel se cambia en la ficha.
- Se rechaza un comando que contenga una contraseña de la bóveda: otros programas podrían leerla.
- Un programa externo cuyo final Hublot no ve, como PuTTY, mantiene la VPN abierta hasta que se apague el PC o se cierre la propia VPN.

## Estado en directo

Marca **Mostrar si los servidores responden** en los ajustes de la carpeta. Hublot comprueba entonces el puerto de cada ficha cada 30 segundos.

| Indicador | Significado |
|---|---|
| Punto lleno | El puerto responde |
| Cruz | El puerto no responde |
| Anillo vacío | Desconocido: aún sin comprobar, resultado demasiado antiguo, o servidor detrás de una puerta de enlace RDP o de un host de salto SSH |

- No se comprueba nada cuando la ventana está minimizada. Como máximo se lanzan 16 pruebas a la vez.
- Cada prueba abre y cierra una conexión: algunos servidores la anotan en su registro.
- Que un puerto responda no demuestra que el servicio funcione.

## Página del cliente

Clic derecho en una carpeta, **Página del cliente…**: los contactos, el número de contrato y las instrucciones que hay que leer antes de intervenir. Todo se guarda con la carpeta mientras escribes. Después, cada ficha de la carpeta muestra un enlace a esta página.

![La página de un cliente](../img/es/client.png)

> No escribas ahí ninguna contraseña: la libreta no es la bóveda.

## Inventario

Clic derecho en una carpeta, **Inventario…**: la lista de sus conexiones con nombre, tipo, dirección, carpeta y etiquetas, en una página para imprimir o enviar. No contiene cuentas, contraseñas ni notas.

## Grupos de inicio

Un grupo abre varias conexiones de golpe: los escritorios, la página web y el terminal de una intervención, por ejemplo.

1. Clic derecho en la carpeta del cliente, **Nuevo grupo de inicio…**.
2. Marca las fichas. Se abrirán en el orden en que las marques.
3. Haz doble clic en el grupo para lanzarlo todo. La paleta también lo ofrece.

![El editor de un grupo de inicio](../img/es/groupe.png)

La bóveda solo se pide una vez. Eliminar un grupo conserva sus fichas.
