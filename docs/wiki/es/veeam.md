# Veeam

Una ficha Veeam muestra los trabajos de copia de seguridad, su último resultado y el estado de los repositorios, sin abrir la consola de Veeam.

![Los trabajos de un servidor Veeam](../img/es/veeam.png)

> Esta parte se ha probado en servidores simulados, todavía no en un servidor Veeam real. Consulta [qué se ha probado](fiabilite.md).

## Crear la ficha

1. **+ Nueva › Veeam**.
2. Host: la dirección del servidor Veeam Backup & Replication. Si no indicas puerto, se añade el 9419, el de su API.
3. Usuario: una cuenta de Windows que tenga un rol en Veeam, como `SERVEUR\administrateur`.
4. Contraseña: guardada en la bóveda o vinculada a Bitwarden.

Para solo mirar, basta el rol **Veeam Backup Viewer**. Hace falta Veeam 11 o posterior, y el puerto 9419 abierto entre tu PC y el servidor.

## Certificado

Veeam suele tener un certificado autofirmado. Hublot muestra su huella y no envía nada antes de que lo aceptes. Si el certificado cambia, Hublot se detiene y te avisa.

## Qué ves

- **Trabajos**: estado, último resultado, última y próxima ejecución. Los trabajos en curso y después los fallidos van al principio.
- **Historial**: las 100 últimas ejecuciones, con el mensaje de Veeam.
- **Repositorios**: espacio ocupado, en rojo a partir del 90 %.

Las horas son las que da el servidor. La página se vuelve a leer cada 30 segundos cuando la pestaña está visible.

## Iniciar, reintentar, detener

Selecciona un trabajo. Cada acción pide confirmación.

- **Iniciar**: el trabajo arranca ahora, con sus ajustes habituales.
- **Reintentar fallidos**: solo se repiten los objetos que han fallado.
- **Detener**: Veeam termina el objeto en curso y después se detiene.

## Si se rechaza la conexión

La contraseña se envía una sola vez, para no bloquear la cuenta. Corrígela en la pestaña y después en la ficha. Una cuenta protegida por la autenticación en dos pasos de Veeam puede ser rechazada: usa entonces una cuenta de servicio.
