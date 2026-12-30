# NAS Synology y QNAP

Una ficha **Synology** o **QNAP** abre la interfaz del NAS en una pestaña e inicia sesión sola.

> Esta parte se ha probado en páginas de inicio de sesión simuladas, todavía no en un NAS real. Consulta [qué se ha probado](fiabilite.md).

## Crear la ficha

1. **+ Nueva › Synology** o **QNAP**.
2. Host: la dirección del NAS. Sin puerto, Hublot usa `https` y el puerto 5001 para Synology, 443 para QNAP. Si no, escribe la dirección completa, como `http://nas.lan:5000` o `http://nas.lan:8080`.
3. Usuario y contraseña: en la bóveda o vinculados a Bitwarden.

## El inicio de sesión en dos páginas

El NAS pide el usuario y después la contraseña en la página siguiente. Hublot rellena el usuario, pasa a la siguiente, espera el campo de la contraseña, lo rellena y confirma.

- La contraseña solo se envía **una vez por pestaña**. Un NAS bloquea tu dirección tras varios rechazos.
- Si se rechaza, o después de cerrar sesión, corrige la ficha y haz clic en **Rellenar**.
- Un código de autenticación en dos pasos lo tienes que teclear tú.
- No se rellena nada si la página no está en la dirección de la ficha.

## La conexión no es privada

Un NAS suele tener un certificado autofirmado. Consulta [Páginas web](web.md) para no volver a ver esta advertencia.
