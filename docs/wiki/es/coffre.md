# Bóveda y contraseñas

La bóveda cifra todas tus contraseñas en `vault.bin`, con una **contraseña maestra** que solo tú conoces.

![Creación de la bóveda](../img/es/coffre.png)

> Sin la contraseña maestra, las contraseñas son irrecuperables. No existe ninguna puerta trasera.

## En el día a día

- Hublot pide la contraseña maestra en la primera conexión que la necesite, o ya al arrancar si está marcada la casilla «solo al iniciar».
- La bóveda se bloquea sola tras **3 horas** sin actividad, cuando bloqueas Windows, o al instante con Ctrl+L o el candado.
- En **Ajustes › Contraseñas**, un deslizador ajusta ese plazo, de 5 minutos a 8 horas. La casilla **Pedir la contraseña maestra solo al iniciar** lo sustituye.
- **Solo al iniciar**: esta casilla mantiene la bóveda abierta hasta que se cierre Hublot, incluso con Windows bloqueado. Bloquéala con Ctrl+L si dejas el PC a otra persona.
- **Mostrar** enseña la contraseña de una ficha durante 30 segundos, consulta [Fichas](fiches.md).
- El bloqueo borra las contraseñas de la memoria. Las sesiones abiertas continúan; para abrir otra, o restablecer una sesión cortada, Hublot vuelve a pedir la contraseña maestra.
- **Menú › Cambiar la contraseña maestra…** vuelve a cifrar toda la bóveda.

## Cifrado

| Elemento | Elección |
|---|---|
| Clave | Argon2id, 64 MiB de memoria, 3 pasadas, sal de 16 bytes |
| Cifrado | XChaCha20-Poly1305, nuevo nonce de 24 bytes en cada escritura |
| Escritura | Archivo temporal y después sustitución: un corte no deja la bóveda dañada |

Una contraseña incorrecta y un archivo alterado dan el mismo error: el cifrado no permite distinguirlos.

## Informe de contraseñas

**Menú › Informe de contraseñas** examina toda la bóveda en este PC. Cada contraseña recibe una puntuación de 0 a 4, por sí misma: **Débil** (0 o 1), **Media** (2) o **Fuerte** (3 o 4). También se señalan las que no han cambiado desde hace más de un año.

![El informe de contraseñas](../img/es/bilan.png)

La puntuación estima cuántos intentos hacen falta para adivinar la contraseña. Tiene en cuenta la longitud, las palabras comunes, las fechas, las repeticiones y las secuencias de teclas.

- Solo depende de la contraseña: las demás fichas no cuentan.
- Todo se calcula en este PC. Hublot no consulta ningún servicio: no sabe si una contraseña ya se ha filtrado.
- Una ficha sin contraseña en la bóveda no tiene puntuación. Con la bóveda bloqueada no se muestra nada.

Un clic en una línea abre la ficha o la cuenta que hay que corregir.
