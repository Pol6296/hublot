# OpenVPN

Una ficha **OpenVPN** abre el perfil de un cliente, por ejemplo «VPN Naviera», desde Hublot. Es **OpenVPN GUI** quien establece la conexión y pide las credenciales.

![Una ficha OpenVPN: estado de la VPN y botón para desconectarse](../img/es/openvpn.png)

## Qué hace falta

- **OpenVPN GUI**, instalado con OpenVPN para Windows. Hublot no instala nada ni toca sus ajustes.
- El perfil `.ovpn` **ya importado** en OpenVPN GUI: aparece en su menú.

> **OpenVPN Connect** no es compatible: ese programa no documenta ninguna forma de abrir un perfil concreto desde otro programa.

## Crear la ficha

1. **+ Nueva › OpenVPN** y después ponle un nombre y una carpeta.
2. **Perfil**: elígelo en la lista, o con **Archivo…** si ya está en las carpetas de OpenVPN GUI.
3. **Guardar**.

Hublot solo guarda el **nombre** del perfil. No lee el archivo `.ovpn`, no lo copia ni lo modifica. El usuario y la contraseña se quedan en OpenVPN GUI.

Si hay varios OpenVPN GUI instalados, elige cuál usar en **Ajustes › Conexiones › OpenVPN**. Ahí también se puede indicar su ruta a mano.

## El estado mostrado

| Estado | En qué se basa Hublot |
|---|---|
| Desconectado | Ningún programa OpenVPN está usando el registro de este perfil |
| Conectando | OpenVPN está en marcha sin haber confirmado el túnel, o se está reconectando |
| Conectado | El registro del perfil dice que el túnel está establecido |
| Desconectando | La orden está dada, OpenVPN aún no ha terminado |
| Error | OpenVPN GUI se ha negado, u OpenVPN se ha detenido antes de terminar |
| Estado desconocido | El registro no se puede leer. Hublot no adivina |

«Conectado» quiere decir que el túnel está establecido. Aun así, un servidor del cliente puede estar apagado: ejecuta entonces [Diagnosticar](diagnostic.md) en su ficha.

## Conviene saber

- Un doble clic de más no vuelve a lanzar nada: un perfil conectado, o en proceso de conexión, se deja como está.
- **Desconectar** solo corta este perfil. Tus demás VPN siguen abiertas, y cerrar Hublot no corta nada.
- En un **grupo de inicio**, pon la ficha OpenVPN en primer lugar: Hublot espera a que termine la conexión antes de abrir las siguientes.
- Para abrir y cortar una VPN automáticamente con las sesiones de un cliente, consulta [VPN del cliente](clients.md).

> Esta función se ha probado con un OpenVPN GUI falso y un túnel OpenVPN aislado en un solo PC. Todavía no se ha probado con una VPN de cliente real, consulta [Qué se ha probado](fiabilite.md).
