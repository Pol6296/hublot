# Ajustes

Ctrl+, abre los ajustes, organizados en seis categorías. Cada cambio se guarda al momento.

## Apariencia

**Idioma**: francés, inglés, alemán, español, portugués de Brasil, ruso, japonés o chino simplificado. El cambio es inmediato, wiki incluida. Tus fichas, tus notas y tus carpetas conservan las palabras que escribiste. Si no eliges nada, una libreta ya usada sigue en francés.

Once temas, que se aplican al instante. **Como Windows** sigue el modo claro u oscuro de Windows. El botón del sol o la luna, arriba a la derecha, cambia entre tu último tema claro y tu último tema oscuro.

![Los temas](../img/es/themes.png)

**Tamaño del texto**: toda la interfaz, del 80 al 150 %, y el terminal aparte, de 9 a 24. Ctrl y +, Ctrl y - también cambian el primero. Hublot conserva los dos de un inicio a otro.

**Columna izquierda**: tres presentaciones, Clásico, Compacto y Cómodo, consulta [Interfaz](interface.md).

## Conexiones

- **Sesiones**: cerrar o no la pestaña cuando te desconectas, consulta [RDP](rdp.md), y preguntar antes de cerrar una sesión conectada.
- **Al iniciar, reabrir las sesiones de la última vez**: preguntar, siempre o nunca, ver más abajo.
- **Rendimiento**: leer o no el [rendimiento de un servidor](fiches.md) en cuanto se muestra su ficha.
- **OpenVPN**: el cliente que usan las fichas [OpenVPN](openvpn.md).
- **Terminal**: programa usado para abrir SSH fuera de Hublot.
- **Comandos de apertura externa**: para VNC, Web y PowerShell, consulta [VNC y PowerShell](vnc.md).
- **Comandos SSH**: los botones que aparecen encima del [terminal](ssh.md).

## Recuperar las sesiones

Hublot recuerda las sesiones abiertas cuando lo cierras. En el siguiente arranque propone reabrirlas: marca las que quieras y después **Reabrir**. El ajuste también permite reabrirlas sin preguntar, o nunca.

![La propuesta de reabrir las sesiones](../img/es/reprise.png)

- Primero se abre la bóveda, si una sesión la necesita.
- Las sesiones se abren una tras otra. Si una falla, las siguientes continúan.
- Una ficha eliminada o en estado «Bloqueado» no se propone.
- Tras un cierre inesperado, la propuesta es la misma. Hublot no recuerda contraseñas ni el contenido de las sesiones.

## Contraseñas

Cuentas compartidas, [bloqueo de la bóveda](coffre.md), [cifrado de la libreta](securite.md), [Windows Hello](coffre.md), informe, [Bitwarden](bitwarden.md) y recuperación desde [Remote Desktop Manager](import.md).

## Copias de seguridad

Consulta [Copias de seguridad](sauvegardes.md).

## Sistema

- **Suspensión**: impide que el PC se suspenda mientras Hublot está abierto, ver más abajo.
- **Archivos**: la ubicación de la libreta, de la bóveda y de los dos registros.

## Impedir la suspensión

Mientras Hublot está abierto, tanto con corriente como con batería:

- la pantalla sigue encendida, incluso después de bloquear con Windows+L;
- cerrar la tapa, el botón de inicio/apagado y el botón de suspensión ya no duermen el PC. Un botón configurado en «Apagar» mantiene su función.

Para ello, Hublot cambia el plan de energía de Windows. Los valores originales se guardan en `veille.json` y se reponen al cerrar Hublot o al apagar Windows. Tras un fallo grave, se reponen en el siguiente arranque de Hublot.

> Cierra Hublot antes de guardar el PC en una mochila: con la tapa cerrada, sigue funcionando y se calienta.

Windows sigue mandando en tres casos: **Inicio › Suspender** elegido a mano, una batería casi vacía y una directiva impuesta por tu empresa.

## Rendimiento

El **benchmark** lanza seis pruebas con datos ficticios. 1000 corresponde al PC de referencia: 2000 es el doble de rápido. Mide el procesador, no la pantalla ni la red.

![El benchmark](../img/es/benchmark.png)

| Prueba | Dónde se nota |
|---|---|
| Búsqueda aproximada | Ctrl+K y el filtro del árbol |
| Escritura y relectura de JSON | El arranque y cada modificación |
| Árbol de carpetas | Cuando cambia el árbol |
| Generación de archivos .rdp | Imperceptible para una conexión |
| Bóveda cifrada | El desbloqueo, lento a propósito |
| Análisis de una exportación de RDM | Durante una migración |

Cinco **optimizaciones** vienen desactivadas. Ninguna modifica Windows.

| Optimización | Qué cuesta |
|---|---|
| Dar prioridad a Hublot sobre los demás programas | Los demás pueden ir un poco más lentos |
| Mantener la velocidad máxima en segundo plano | Un poco más de batería |
| Usar la tarjeta gráfica más potente | Batería, calor y memoria; se activa en el próximo arranque |
| Desactivar animaciones | Las aperturas se ven más bruscas. También se desactivan si Windows las desactiva |
| Medir el PC con menos frecuencia | La barra inferior se actualiza cada 10 segundos en lugar de cada 2 |
