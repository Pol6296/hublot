# Venir de RDM, mRemoteNG o KeePass

Primero Remote Desktop Manager (RDM); mRemoteNG y KeePass están más abajo.

Venir de RDM se hace en tres pasos, en este orden. **Las contraseñas vienen al final, aparte.**

1. Exportar desde RDM, sin cifrar el archivo.
2. Importar ese archivo en Hublot.
3. Recuperar las contraseñas.

Hublot muestra estos tres pasos en el primer arranque, en **menú › Migrar desde RDM…**, en **menú › Importar conexiones…** y en **Ajustes › Contraseñas**. Puedes detenerte después del paso 2 y continuar más tarde.

![Los tres pasos](../img/es/migration.png)

## 1. Exportar desde RDM, sin cifrar el archivo

1. En RDM, abre **Archivo › Exportar › Exportar bóveda (.rdm)**.
2. Marca **Incluir credenciales**.
3. **No marques «Cifrar con la clave maestra»**: Hublot no podría leer nada.

Estos nombres pueden variar un poco según tu versión de RDM. En inglés: **File › Export › Export vault (.rdm)**, **Include credentials** y **Encrypt with the master key**. **Exportar bóveda (.xml)** da el mismo contenido y también sirve.

El archivo no está cifrado: elimínalo cuando hayas terminado.

## 2. Importar ese archivo en Hublot

Haz clic en **Tengo mi archivo: elegirlo**. No se añade nada antes de que hagas clic en **Importar**.

![La vista previa antes de importar](../img/es/import.png)

Desde **menú › Importar conexiones…**, la vista previa permite desmarcar entradas, guardarlo todo en una carpeta y elegir qué hacer con los duplicados: omitirlos, completar la ficha existente o importarlos de todos modos. Esta pestaña también acepta un archivo `.csv` o `.rdp`, el `confCons.xml` de mRemoteNG, una base KeePass `.kdbx` y la exportación JSON de Hublot.

| En RDM | En Hublot |
|---|---|
| RDP | RDP |
| SSH, PuTTY, túnel SSH | SSH |
| VNC | VNC |
| Navegador web | Web |
| PowerShell remoto | PowerShell |
| Carpeta | Carpeta |

Las credenciales, los documentos y otros tipos no tienen equivalente. Se muestran en una lista y se dejan aparte.

Al final, Hublot dice lo que queda por hacer: «12 fichas importadas, 9 contraseñas por recuperar».

## 3. Recuperar las contraseñas

Es un paso aparte: la exportación no basta, porque RDM cifra en ella las contraseñas. Hublot se las pide directamente a RDM, en este PC, y las guarda en tu bóveda.

Haz clic en **Recuperar las contraseñas ahora**. Hublot abre tu bóveda, comprueba después este PC y dice lo que falta:

| Hace falta | Para instalarlo |
|---|---|
| Remote Desktop Manager | Ejecuta Hublot en el PC en el que usas RDM |
| PowerShell 7.6 o posterior | En el Terminal: `winget install --id Microsoft.PowerShell --source winget` |
| El módulo Devolutions | En PowerShell 7: `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force` |

Instala lo que falte, haz clic en **Volver a comprobar** y después en **Recuperar**.

Las contraseñas pasan directamente de RDM a la bóveda, sin archivo intermedio. Solo se completan las fichas que no la tienen. Si varias entradas con el mismo nombre tienen contraseñas distintas, la ficha se deja vacía y se señala.

Si la lectura se detiene a medias, lo que ya está en la bóveda se queda. **Reintentar** solo pide lo que falta.

## Faltan mis contraseñas

Es normal justo después de importar: falta el paso 3.

- **Hublot muestra «9 contraseñas por recuperar»**, en la pantalla de inicio y en la barra de estado. Haz clic ahí y sigue el paso 3. El recordatorio permanece hasta la última contraseña, aunque cierres Hublot.
- **Prefieres escribirlas tú**: haz clic en **Las escribiré yo**. El recordatorio desaparece. Siempre puedes cambiar de opinión en **Ajustes › Contraseñas**.
- **«Este archivo parece cifrado por completo»**: seguramente se exportó con una clave maestra, y solo RDM puede abrirlo. Repite el paso 1 dejando **Cifrar con la clave maestra** sin marcar y haz clic en **Elegir otro archivo**.
- **«Esta exportación se hizo sin las credenciales»**: puedes continuar, el paso 3 pedirá las contraseñas a RDM.
- **«Sin contraseña encontrada en RDM»**: ninguna entrada de RDM tiene ese nombre con una contraseña legible. Edita la ficha y escríbela.
- **La misma cuenta sirve en todas partes**: una [cuenta compartida](clients.md) evita volver a escribirla ficha por ficha. Las fichas que cubre salen del recordatorio.

## Venir de mRemoteNG

Importa directamente `confCons.xml`, en `%APPDATA%\mRemoteNG` (o junto al programa, en la versión portátil). Hublot no modifica ese archivo.

| En mRemoteNG | En Hublot |
|---|---|
| RDP | RDP, con su puerta de enlace y sus ajustes de pantalla |
| SSH1, SSH2 | SSH |
| VNC, ARD | VNC |
| HTTP, HTTPS | Web |
| PowerShell | PowerShell |
| Telnet | Telnet |
| Rlogin, RAW, programa externo | No se incluyen, se muestran en una lista |

- **Las contraseñas no se incluyen**: mRemoteNG las cifra y Hublot no puede leerlas. La vista previa dice cuántas son. Una [cuenta compartida](clients.md) evita volver a escribirlas una a una.
- **Ajustes no incluidos** muestra lo que Hublot no tiene, como la dirección MAC o la sesión de PuTTY, con el número de conexiones afectadas.
- Se aplica la herencia de las carpetas: cada ficha recibe el valor heredado.
- Un archivo cifrado **por completo** se rechaza. Desactiva esa opción en mRemoteNG, guarda, importa y vuelve a activarla.

## Venir de KeePass

Hublot lee una base `.kdbx` directamente, sin pasar por una exportación en claro.

![La apertura de una base KeePass](../img/es/keepass.png)

1. **Menú › Importar conexiones…** y elige tu base.
2. Escribe su contraseña y, si tiene uno, elige su archivo de clave. Hublot los usa una vez y no los conserva.
3. Revisa la vista previa e importa. Las contraseñas van a tu bóveda.

- El tipo sale de la dirección: `rdp://`, `ssh://`, `https://`… Si no hay indicación, elígelo en **Asignar tipo**.
- Los grupos pasan a ser carpetas.
- La papelera, el historial, los archivos adjuntos y los campos personalizados no se incluyen. La vista previa los cuenta.
- Una nota protegida en KeePass tampoco se incluye: las notas de Hublot no están en la bóveda. Consérvala en KeePass.
- Una contraseña que remite a otra entrada (`{REF:…}`) queda vacía.
- Formatos admitidos: KDBX 3 y 4. Una base protegida con una YubiKey o cifrada con Twofish no se abre.
- La apertura puede tardar hasta un minuto si la base está configurada para ser lenta.

## Exportar la libreta

**Menú › Exportar la libreta (JSON)…** escribe todas las fichas, sin ninguna contraseña.
