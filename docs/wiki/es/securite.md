# Archivos y seguridad

## Los archivos de Hublot

Todo está junto a `hublot.exe`.

| Archivo | Contenido | Cifrado |
|---|---|---|
| `data.json` | Fichas, carpetas, grupos, ajustes | Opcional |
| `vault.bin` | Contraseñas | Sí |
| `hello.bin` | Clave de la bóveda, si [Windows Hello](coffre.md) está activado | Sí |
| `journal.jsonl` | Registro de conexiones | Opcional |
| `hublot.log`, `hublot-ancien.log` | Registro técnico | No |
| `scans.json` | Escaneos de red guardados | Opcional |
| `releves.json` | Últimos estados leídos para el [panel general](tableau.md) | Opcional |
| `layout.json` | Disposición de la ventana | Opcional |
| `langue.txt` | Idioma elegido | No |
| `icons/` | Imágenes importadas | No |
| `webview/` | Cookies y caché de las páginas web | Por Windows, en parte |
| `veille.json` | Ajustes de energía de Windows que hay que reponer | No |
| `avant-restauration/` | Copias hechas antes de una restauración o un cifrado | Bóveda, y libreta si lo estaba |
| `data.json.vN.bak` | Copia hecha antes de una conversión de formato | No |

> Si la libreta no está cifrada, quien abra esta carpeta puede leer los nombres de los servidores, las cuentas y los comandos SSH. No escribas nunca una contraseña en un comando o una nota, y protege el disco con BitLocker.

## Cifrar la libreta

**Ajustes › Contraseñas › Protección de la libreta › Cifrar la libreta…** Es opcional y reversible.

![La confirmación antes de cifrar](../img/es/chiffrer.png)

- Los archivos «Opcional» de la tabla se cifran con XChaCha20-Poly1305, como la bóveda. Su clave se genera al azar y se guarda **en la bóveda**.
- Hublot pide la contraseña maestra en cada arranque. Antes no se muestra nada.
- Justo antes se hace una copia verificada de la libreta, en `avant-restauration/`. Está sin cifrar: elimínala desde el mismo ajuste cuando te quedes tranquilo.
- Hublot señala las copias que siguen sin cifrar, junto al exe y en tus carpetas de copias de seguridad. **No elimina nada sin ti.**

Las limitaciones que hay que conocer:

- **Si olvidas la contraseña maestra o pierdes `vault.bin`, también pierdes la libreta.** Mantén una copia de seguridad programada, que contiene las dos cosas.
- El registro técnico, los perfiles de las páginas web, tus antiguas copias de seguridad y los archivos que exportas (.rdp, CSV) siguen siendo legibles.
- Eliminar una copia sin cifrar es un borrado normal: una herramienta de recuperación aún puede encontrar fragmentos en el disco. BitLocker protege mejor.
- Bloquear la bóveda no oculta una libreta ya abierta en pantalla.
- La optimización «Usar la tarjeta gráfica más potente» no se aplica: ese ajuste se lee antes de abrir la libreta.
- Una versión de Hublot anterior a la 0.15 no lee una libreta cifrada. Primero **Descifrar…**.

## Windows Hello, qué cambia

Sin la opción, solo la contraseña maestra abre la bóveda. Con ella, hay una **segunda forma de entrar**: quien conozca tu PIN de Windows y use tu sesión puede abrir la bóveda.

- `hello.bin` contiene la clave de la bóveda, cifrada. Para leerla hace falta una firma que Windows solo da después de tu huella, tu cara o tu PIN. La clave de Windows no sale del PC.
- La contraseña maestra no se escribe en ningún sitio, ni siquiera cifrada. `vault.bin` no cambia.
- `hello.bin` no entra en ninguna copia de seguridad. Copiado en otro PC, no sirve de nada.
- Un PIN corto protege menos que una contraseña maestra larga. Un programa malicioso ejecutado en tu sesión también puede mostrar una petición de Windows Hello: acepta solo la que acabas de pedir.

## Qué hace Hublot en la red

Solo contacta con las máquinas de tus fichas, las que indicas en las herramientas de red, la VPN de una carpeta y, si lo usas, Bitwarden mediante `bw`. En cada arranque, también pregunta a GitHub el número de la última versión, sin enviar nada de tu libreta ni de tu PC. No envía ninguna estadística ni instala nada sin tu permiso.

El [estado en directo](clients.md) viene desactivado. Una vez activado, comprueba el puerto de las fichas de la carpeta cada 30 segundos.

## Las verificaciones

- **SSH**: huella mostrada antes de la contraseña; una clave cambiada se rechaza.
- **Host de salto SSH**: se verifica la clave de cada servidor; túnel abierto solo en este PC, mientras dure la pestaña; nunca una conexión directa en su lugar.
- **Proxmox y vCenter**: un certificado desconocido se muestra antes de enviar nada; un certificado cambiado se señala.
- **Web**: las credenciales solo se rellenan en la dirección de la ficha; un certificado desconocido se señala, salvo si lo has aceptado en la [ficha](web.md).
- **OpenVPN**: Hublot da a OpenVPN GUI el nombre del perfil, nunca unas credenciales, y lee su registro para conocer el estado. Consulta [OpenVPN](openvpn.md).
- **Programas externos**: el host, el usuario y el dominio se comprueban y después se pasan sin shell. Una ficha importada no puede colar un comando.

## Actualizar Hublot

Cuando se publica una versión más reciente, Hublot lo anuncia y aparece **Instalar la versión…** («Instalar la…» en una ventana estrecha) abajo a la izquierda, junto al número de versión. Haz clic para leer las novedades y después **Instalar** o **Más tarde**. Para buscarla tú: el icono del mismo sitio, o «actualización» en la paleta Ctrl+K.

![La versión nueva, sus notas y el botón Instalar](../img/es/mise-a-jour.png)

1. Hublot descarga `hublot.exe` en su carpeta, con el nombre `hublot.exe.nouveau`.
2. Comprueba su tamaño y su huella SHA-256, la que GitHub publica con la versión. Un archivo distinto se borra y nunca se ejecuta.
3. Ocupa el lugar del exe antiguo. **Reiniciar ahora** cierra Hublot y abre la versión nueva. Puedes esperar: nada cambia antes del reinicio.

Si un paso falla, se sigue usando la versión instalada. Las versiones preliminares nunca se ofrecen.

> Esta huella demuestra que el archivo es el publicado en GitHub, y nada más: el exe no está firmado. No protegería frente a una cuenta de GitHub robada.

## Volver a una versión anterior

Una versión nueva puede convertir la libreta. Conserva la antigua como `data.json.vN.bak`. Para volver de la 0.19.0 a la 0.18.2: cierra Hublot, aparta `data.json`, cambia el nombre de `data.json.v18.bak` a `data.json` y vuelve a poner el exe de la 0.18.2, disponible en las versiones publicadas en GitHub. Recuperas la libreta de antes de la actualización; `vault.bin` no cambia. Una versión demasiado antigua se niega a guardar una libreta más reciente, para no dañarla.
