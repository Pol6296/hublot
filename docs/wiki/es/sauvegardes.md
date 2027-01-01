# Copias de seguridad

**Ajustes › Copias de seguridad** copia tus datos a una o varias carpetas: otro disco, un recurso compartido, OneDrive, Google Drive.

![Los ajustes de las copias de seguridad](../img/es/sauvegardes.png)

## Ajustes de un destino

- **Programación**: cada día a una hora fija, o a intervalos regulares.
- **Retención**: el número de copias que se conservan. Las más antiguas se eliminan, y solo las creadas por Hublot.
- **Copiar ahora** hace una copia al momento.
- Se muestra el último éxito o error. Un fallo además lanza una notificación.

Las programaciones se comprueban cada 30 segundos mientras Hublot está abierto. Una copia no realizada se hace en el siguiente arranque. Una copia fallida se reintenta al cabo de 30 minutos.

## Saber si tus copias están bien

La **barra inferior** avisa cuando no hay ninguna copia programada, o cuando la última falta, falla, es demasiado antigua o está dañada. Un clic abre esta página.

Hublot vuelve a leer la última copia de cada destino después de hacerla, al arrancar y luego cada 12 horas: archivos presentes, contenido idéntico al original, libreta legible, bóveda reconocida. La línea **Verificación** da el resultado. **Verificar** repite esta comprobación.

Se conservan los **20 últimos intentos** de cada destino, con el motivo de cada fallo.

| | Qué demuestra |
|---|---|
| Verificación de la copia | Los archivos están, intactos y legibles |
| Prueba de restauración | La libreta se lee entera y la bóveda se abre con tu contraseña maestra |

Solo la prueba demuestra que podrás volver atrás. Hublot muestra la fecha de la última prueba completa y te propone repetirla al cabo de 90 días.

> Las copias anteriores a la 0.15 no tienen huellas. Hublot verifica que se leen, sin poder decir si ha cambiado algún byte.

## Contenido

Cada copia es una carpeta `hublot-YYYYMMDD-HHMMSS` con la libreta, la bóveda siempre cifrada, el registro de conexiones, los escaneos guardados, los iconos importados y la huella SHA-256 de cada archivo. Si la [libreta está cifrada](securite.md), su copia también. Se escribe con un nombre temporal, se verifica y después se renombra. La página de ajustes recuerda qué está cifrado y qué no.

No se copian: el registro técnico, la disposición de los paneles ni los inicios de sesión que guardan las páginas web.

## Copias antiguas de la libreta

Hublot copia la libreta antes de cada cambio de formato, junto al exe (`data.json.vN.bak`). Después de una actualización, propone una vez eliminar las más antiguas. **Ajustes › Copias de seguridad › Copias antiguas de la libreta** lo hace cuando quieras.

![La lista de las copias que se van a eliminar](../img/es/copies.png)

Las **dos más recientes** se conservan siempre, así como la que permite volver a la versión anterior. No se elimina nada sin tu permiso. Nunca se propone una copia con un formato más reciente que el de tu Hublot.

## Restaurar

**Ajustes › Copias de seguridad › Restaurar una copia…** devuelve la libreta y la bóveda a una fecha anterior.

![La lista de las copias que se pueden restaurar](../img/es/restaurer.png)

1. Cierra tus sesiones y elige una fecha en la lista. **Elegir una carpeta…** sirve para otro disco, o si la libreta es ilegible.
2. **Hacer una prueba** lo lee todo, sin sustituir nada. Con la contraseña maestra de aquel día, también abre la bóveda de la copia. Sin ella, lo dice.
3. **Continuar**, lee lo que va a cambiar y después **Restaurar**.
4. Abre la bóveda con la contraseña maestra **del día de la copia**.

- El estado actual se copia primero en `avant-restauration/`, junto a `hublot.exe`. Aparece en la misma lista, para volver atrás. Se conservan las cinco últimas copias.
- Una copia dañada o incompleta se marca como **inutilizable** y no se puede elegir.
- Si la escritura falla a medias, se repone el estado anterior.
- Una copia hecha antes de cifrar la libreta la deja sin cifrar. Hublot te avisa.
- El registro de conexiones y los destinos de copia siguen siendo los de hoy.
- Una copia hecha por una versión de Hublot más reciente se rechaza.

## A mano

Si Hublot ya no arranca, ciérralo, guarda una copia de la carpeta y copia `data.json`, `vault.bin`, `journal.jsonl`, `scans.json` e `icons/` de la copia de seguridad junto a `hublot.exe`.
