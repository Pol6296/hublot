# Interfaz

## La ventana

- **Arriba**: la búsqueda (Ctrl+K), **+ Nueva**, las herramientas de red, el tema, el candado de la bóveda y el menú.
- **A la izquierda**: los favoritos y las conexiones recientes, y después el árbol de conexiones. La pestaña **Herramientas**, al lado, abre las [herramientas de red](outils.md). Ctrl+B, o el botón a la derecha del nombre Hublot, la oculta y la recupera.
- **En el centro**: las pestañas, donde se abren las fichas, las sesiones y las herramientas.
- **Abajo**: una advertencia si una [copia de seguridad](sauvegardes.md) da problemas, la versión y la búsqueda de [actualizaciones](securite.md), el número de conexiones, el estado de la bóveda y después el procesador, la memoria, el disco del sistema y el tráfico de red del PC.

## Buscar y lanzar: la paleta

Ctrl+K abre la paleta. Escribe unas letras en orden, sin preocuparte por las tildes: `srvad` encuentra `SRV-AD01`. La búsqueda abarca el nombre, la dirección, la carpeta, el usuario y las etiquetas.

![La paleta Ctrl+K](../img/es/palette.png)

- **Intro** conecta, **Ctrl+Intro** abre la ficha.
- **Filtros**, en la paleta y en el árbol:

| Filtro | Encuentra |
|---|---|
| `client:acme` | Las fichas de una carpeta |
| `type:ssh` | Un tipo: rdp, ssh, web, vnc, proxmox, vcenter, veeam… |
| `name:srv` `host:10.0` `account:admin` `tag:prod` | Un campo concreto |
| `state:down` | up, down, unknown, favorite, maintenance, retired, locked |

`client:acme type:ssh pare` combina dos filtros y una búsqueda. El mismo filtro escrito dos veces equivale a «o». Entre comillas si el valor contiene un espacio: `client:"acme lyon"`. Los nombres en francés también funcionan: `nom:`, `hote:`, `compte:`, `etat:injoignable`.
- Las acciones también están ahí: escribe «escáner», «registro», «tema» o «wiki».
- El menú ≡, arriba a la derecha, abre también esta wiki y, justo debajo, las **Notas de la versión**: lo que ha cambiado cada versión, desde la primera.

## Tres presentaciones de la columna izquierda

**Ajustes › Apariencia › Columna izquierda**. La elección se aplica al instante y se mantiene en el próximo arranque.

![Las tres presentaciones: Clásico, Compacto y Cómodo](../img/es/colonnes.png)

| Presentación | Para qué |
|---|---|
| Clásico | Una línea por ficha. Las carpetas de los clientes destacan y unas líneas unen sus subcarpetas. Es la opción inicial |
| Compacto | El máximo de fichas en pantalla: líneas apretadas, número de fichas junto al nombre, carpetas sin icono |
| Cómodo | Dos líneas por ficha, con el tipo y la dirección, y un botón para conectarse en la línea elegida o señalada con el ratón |

Favoritos, carpetas, búsqueda, clic derecho y atajos son iguales en todas.

## Ver qué está abierto

| Indicador | Significado |
|---|---|
| Ventanita vacía | La ficha está abierta en una pestaña |
| Ventanita llena y barra a la izquierda | Es la pestaña que se está mostrando |
| Un número al lado | El número de pestañas abiertas de esa ficha |
| Fondo de color | La ficha seleccionada |
| Contorno | La línea que tiene el foco del teclado |

Una carpeta plegada también muestra si alguna de sus fichas está abierta. Deja el ratón sobre una línea para leer su nombre completo, su carpeta y su estado.

> «Abierta en una pestaña» no quiere decir «conectada»: la pestaña puede mostrar la ficha, o una sesión cortada. El punto y la cruz del [estado en directo](clients.md) hablan del servidor, no de tus pestañas.

## El árbol

- **Un clic** muestra la ficha, **un doble clic** conecta. **Ctrl+clic** o un clic con la rueda abre una pestaña más.
- **Arrastra una ficha, una carpeta o un grupo**: una línea muestra dónde quedará, encima o debajo de una fila. Si lo sueltas en el centro de una carpeta, entra en ella. Una ficha soltada sobre un grupo de inicio se añade a él. Cerca de un borde, la lista se desplaza.
- **Sin el ratón**: Alt+↑ y Alt+↓, o **Subir** y **Bajar** con el clic derecho. **Ordenar su contenido por nombre**, con el clic derecho en una carpeta ordenada a mano, restablece el orden automático.
- **Varias fichas a la vez**: haz clic en la primera y después en la última con **Mayús**. **Ctrl+Mayús+clic** añade o quita una sola ficha. Arrástralas juntas, o usa el clic derecho para abrirlas, [cambiarlas juntas](fiches.md), moverlas, añadirlas a un grupo o eliminarlas. Esc anula la selección.
- El campo **Filtrar** solo deja las fichas que coinciden. Las dos flechas despliegan o pliegan todo.
- **Clic derecho en una ficha**: conectar, abrir externamente, editar, cambiar el nombre, duplicar, favoritos, copiar el host o la contraseña, [diagnosticar](diagnostic.md), exportar a .rdp, añadir a un grupo, mover, eliminar.
- **Clic derecho en una carpeta**: nueva conexión, nueva subcarpeta, nuevo grupo de inicio, ajustes de la carpeta, cambiar el nombre, icono y color, subir o bajar, eliminar.
- **Clic derecho en un hueco**: nueva conexión o nueva carpeta, incluso con la libreta vacía.
- **Deshacer una eliminación**: desde la notificación, con Ctrl+Z o con un clic derecho en el vacío. Fichas, grupos, ajustes y contraseñas vuelven a su sitio, hasta la próxima eliminación o hasta cerrar Hublot.

> **Eliminar la carpeta y su contenido…** borra también sus subcarpetas, sus fichas y las contraseñas guardadas de estas. Hublot muestra primero la lista y avisa si una ficha sirve de host de salto SSH o si hay una sesión abierta. Ctrl+Z lo deshace hasta la próxima eliminación o hasta cerrar Hublot; después, solo una [copia de seguridad](sauvegardes.md) permite volver atrás.

Mientras haya un filtro activo, el orden no se puede cambiar: parte de las líneas está oculta.

![Eliminar una carpeta: la lista de lo que se va a borrar](../img/es/supprimer-dossier.png)

## Varias sesiones una al lado de otra

Arrastra una pestaña hacia un borde de la zona central: se crea una zona. Las zonas se anidan y sus separadores se mueven con el ratón. Cada zona conserva su propio teclado.

Los paneles de la izquierda se mueven de la misma forma. Cerrar un panel lo oculta; **menú › Disposición** lo vuelve a mostrar. La disposición se guarda en `layout.json` y se recupera al arrancar. Una sesión vuelve como ficha: nada se conecta solo.

Cerrar la pestaña de una sesión conectada (RDP, SSH, VNC, PowerShell), o Hublot con sesiones abiertas, pide confirmación. Se desactiva en **Ajustes › Conexiones › Sesiones**.

**Menú › Disposición › Restablecer disposición** devuelve todo a su sitio original.

## Modo discreto

El ojo tachado, arriba a la derecha, cubre con una banda los nombres de clientes y servidores, las direcciones IP, los dominios y los contactos, por ejemplo al compartir la pantalla. Otro clic los muestra de nuevo. Siempre está desactivado al iniciar Hublot.

![El modo discreto](../img/es/discret.png)

> Un escritorio RDP o VNC y una página web siguen visibles, igual que un nombre que no está en tu libreta. Una carpeta con un nombre corriente, como «Cliente» o «Servidores», no se cubre. Comprueba la pantalla antes de compartirla.

## Temperatura del procesador

Muchos PC no la dan sin derechos de administrador. Hublot muestra entonces la del chip gráfico, y lo indica al pasar el ratón.
