# Escritorio remoto (RDP)

## En Hublot o en mstsc

De forma predeterminada, el escritorio se muestra en una pestaña. Hublot usa el componente de Escritorio remoto de Windows, el mismo motor que `mstsc`. La resolución sigue el tamaño de la pestaña, medio segundo después del último cambio.

Algunos casos se abren siempre en `mstsc`, porque el componente no los gestiona:

- archivo .rdp firmado;
- RemoteApp;
- varios monitores;
- host de Azure AD / Entra ID, Remote Credential Guard o administración restringida;
- consola de una máquina Hyper-V;
- servidor KDC.

## Fin de sesión y reconexión

| Qué ocurre | Qué hace Hublot |
|---|---|
| Te desconectas o cierras tu sesión de Windows | La pestaña se cierra |
| Se corta la red | Cinco intentos como máximo, tras 2, 5, 10, 20 y 30 segundos. **Cancelar** los detiene |
| Contraseña rechazada, sesión retomada en otro sitio o cerrada por un administrador | La pestaña se queda, con la causa y **Reconectar** |
| Causa desconocida | La pestaña se queda |

- Hublot **nunca** reintenta tras un rechazo: tu cuenta podría bloquearse.
- La misma regla vale para [SSH](ssh.md). Una pestaña [VNC](vnc.md) se queda siempre abierta: ese protocolo no dice quién ha cortado.
- Si la [VPN del cliente](clients.md) se ha caído, Hublot la restablece con el primer intento, si es una VPN de Windows que él ha abierto.
- Para conservar la pestaña después de una desconexión, desmarca **Ajustes › Conexiones › Cerrar la pestaña cuando me desconecte**.
- Poner **Volver a conectar si se interrumpe la conexión** en **No**, en la página **Experiencia** de una ficha, suprime también los intentos automáticos.

![Una sesión cortada, a la espera del siguiente intento](../img/es/reconnexion.png)

## Servidor detrás de otro

Para un escritorio accesible solo desde un servidor SSH, elige ese servidor en **Pasar por**, consulta [SSH](ssh.md). Para una puerta de enlace de Escritorio remoto de Microsoft, usa la página **RD Gateway**.

## Adónde va la contraseña

- **Pestaña de Hublot**: se transmite en memoria al componente de Windows.
- **mstsc**: se confía al Administrador de credenciales de Windows, destino `TERMSRV/hôte`, para la sesión de Windows en curso. Se retira al cerrar `mstsc`, como muy tarde a los 60 segundos. Si ya había una, se repone.

La contraseña nunca está en un archivo .rdp ni en una línea de comandos.

## Las páginas de opciones

| Página | Contenido |
|---|---|
| General | Consola (modo Administrador), host de Entra ID, máquina Hyper-V |
| Pantalla | Tamaño del escritorio, pantalla completa, varios monitores, zoom, colores, barra de conexión |
| Recursos locales | Sonido, micrófono, teclas de Windows, teclado, portapapeles, impresoras, discos, tarjetas inteligentes, cámaras, USB |
| Programas | RemoteApp, programa de inicio, programa local que se lanza tras conectar |
| Experiencia | Tipo de conexión, fondo de pantalla, fuentes, animaciones, caché, compresión, reconexión |
| Autenticación | NLA, Entra ID, Remote Credential Guard, administración restringida, KDC |
| RD Gateway | Servidor de puerta de enlace, modo de conexión, excepción para las direcciones locales |
| Avanzado | Mover el ratón, UDP, área de trabajo, equilibrio de carga, broker |

**Predeterminado** significa que Hublot no escribe la opción: Windows mantiene su comportamiento.

- **Hyper-V**: el identificador de la máquina virtual hace pasar la conexión por el puerto 2179 del host.
- **Mover el ratón**: cuando `mstsc` está en primer plano, mueve el ratón un píxel de ida y vuelta, cada 60 segundos de forma predeterminada. Solo sirve para las sesiones abiertas en `mstsc`.

## Archivos .rdp

- **Importar**: menú, **Importar conexiones…**, y elige el archivo. Las claves desconocidas, su orden y la codificación se conservan.
- **Exportar**: clic derecho en la ficha, **Exportar a .rdp…**. Solo se reescriben las líneas que has cambiado.
- **Archivo firmado**: mientras no cambie ningún campo firmado, Hublot usa el archivo original, byte por byte. Si modificas uno, te avisa antes de guardar, porque un broker RDS puede rechazar un archivo sin firma.
