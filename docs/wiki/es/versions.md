# Notas de la versión

Lo que cada versión de Hublot ha añadido, mejorado y corregido. La más reciente está arriba.

> Probado solo con simulaciones: Windows Hello, iLO, iDRAC, Proxmox, vCenter, Hyper-V, Veeam, NAS, Telnet y puerto serie. Consulta [Qué se ha probado](fiabilite.md).

## 0.21.0 · Rendimiento, páginas de cliente y derecho a equivocarse

1 de enero de 2027

- **Rendimiento de un servidor** en su ficha: procesador, memoria, discos y red, con los detalles técnicos. Windows y Linux, sin instalar nada.
- **Página del cliente**: contactos, número de contrato e instrucciones, a un clic de cada ficha.
- **Deshacer una eliminación**: con un botón o Ctrl+Z, contraseñas incluidas.
- **Contraseñas anteriores**: las cinco últimas de cada ficha quedan en la bóveda, con su fecha.
- **Inventario de un cliente**: la lista de sus servidores, para imprimir o enviar, sin cuentas ni contraseñas.
- **Archivos arrastrados** del Explorador a un servidor SSH.
- **Modo discreto**: un botón oculta los nombres de clientes y las direcciones al compartir la pantalla.

## 0.20.0 · Lectura más cómoda, informes y avisos

1 de enero de 2027

- **Informe de intervención**: una página por cliente, con fechas, duraciones y servidores, para enviar o imprimir.
- **Certificados**: Hublot avisa antes de que caduque el de una página web.
- **Caída de un host**: el multi-ping envía una notificación de Windows cuando se cae o vuelve, incluso con Hublot minimizado.
- **Tamaño del texto** ajustable, para la interfaz y para el terminal, conservado de un inicio a otro.
- **Columna izquierda** oculta o recuperada con Ctrl+B.
- **Páginas centradas**: Ajustes, Panel general, Hardware e Importación, como las herramientas de red.

## 0.19.1 · Herramientas de red más claras

1 de enero de 2027

- **Un solo menú** en las herramientas de red: la página ya no repite el del panel izquierdo.
- **Página centrada**: su contenido se adapta al ancho de la ventana y queda en el medio.

## 0.19.0 · Retomar el trabajo, y más hardware

1 de enero de 2027

- **Recuperar las sesiones**: al iniciar, Hublot propone volver a abrir las de la última vez.
- **Editar varias fichas** a la vez, con vista previa antes y deshacer después. Ctrl+E abre la ventana.
- **Estado de un servidor**: discos, RAID, fuentes, ventiladores y temperaturas, leídos en la iLO o la iDRAC.
- **Hyper-V**: máquinas, estado, instantáneas y consola, como en Proxmox y vCenter.
- **Telnet y puerto serie**: la consola de un switch en una pestaña, con la señal Break.
- **Traceroute**, en Herramientas de red, en cada ficha y en el diagnóstico.
- **Importar KeePass**: una base KDBX 3 o 4 entra directamente en la bóveda.
- **Windows Hello** abre la bóveda con huella, cara o PIN. Desactivado al principio.
- **Copias antiguas de la libreta**: Hublot propone limpiarlas.
- **Notas de la versión**: esta página.

## 0.18.2 · Ocho idiomas y perfiles de red

31 de diciembre de 2026

- **Idiomas**: francés, inglés, alemán, español, portugués, ruso, japonés y chino, wiki incluida.
- **Perfiles de red**: dirección, puerta de enlace y DNS de una tarjeta cambiados con un clic, con vuelta atrás.
- **Venir de RDM**: tres pasos en pantalla. Una exportación cifrada se reconoce y se explica.
- **Bóveda**: bloqueo tras 180 minutos sin actividad, ajustable con un control deslizante.
- **Corregido**: una causa conocida de cierre inesperado al salir, ligada a los controladores gráficos.

## 0.18.1 · La contraseña maestra cuando quieras

30 de diciembre de 2026

- **Plazo a tu elección**: de 5 minutos a 8 horas sin actividad, o solo al iniciar.
- **Corregido**: un rechazo de OpenVPN que tarda en llegar se muestra, en lugar de dejar «Conectando».

## 0.18.0 · Ver lo que está abierto

30 de diciembre de 2026

- **Fichas abiertas**: una marca en el árbol muestra las fichas abiertas y la que está en pantalla.
- **Tres columnas izquierdas**: Clásico, Compacto o Cómodo.
- **Ver una contraseña**: botón «Mostrar», durante 30 segundos, con la bóveda abierta.
- **OpenVPN**: una ficha abre el perfil de un cliente con OpenVPN GUI.
- **Logotipos** de Aruba, HPE, vCenter, ESXi y Hyper-V, dibujados para Hublot.
- **Copias de seguridad**: historial de intentos y aviso para probar una restauración.
- **Confirmación** antes de cerrar una sesión conectada.
- **Cambiado**: cada contraseña se valora por sí misma, sin señalar las que sirven para varias fichas.

## 0.17.0 · Hublot se actualiza

30 de diciembre de 2026

- **Actualización integrada**: Hublot anuncia una nueva versión, muestra las novedades y luego descarga, comprueba y sustituye el exe cuando haces clic.
- **Buscar actualizaciones** cuando quieras, junto al número de versión.
- **Corregido**: un programa que se detiene nada más iniciarse ya no deja su pestaña abierta.

## 0.16.0 · El árbol, a tu manera

30 de diciembre de 2026

- **Ordenar el árbol**: arrastra una ficha o una carpeta encima, debajo o dentro, o usa Alt+↑ y Alt+↓.
- **Seleccionar varias fichas** con Mayús+clic, y luego moverlas, abrirlas o eliminarlas juntas.
- **Eliminar una carpeta entera**, después de ver la lista de lo que se va.
- **Logotipos automáticos** según el tipo y el nombre de la ficha: Windows, Proxmox, VMware, Veeam, Synology, Sophos…
- **Corregido**: la ventana de icono y color cabe en una pantalla pequeña.

## 0.15.0 · Más fiable

30 de diciembre de 2026

- **Copias de seguridad comprobadas**: Hublot avisa de una copia ausente, antigua o dañada.
- **Libreta cifrada**, opcional: nombres, direcciones, cuentas y comandos.
- **Panel general** por cliente: servidores inaccesibles, copias fallidas, máquinas apagadas.
- **Diagnosticar** una conexión: nombre, red, puerto, certificado o clave SSH.
- **Importar mRemoteNG**, con vista previa y duplicados.
- **Filtros de búsqueda** por cliente, tipo, cuenta o estado.
- **Corregido**: cursor que cambiaba sin parar, teclado perdido al volver a un terminal, ficha cerrada sin avisar, contraseña rechazada enviada de nuevo a Proxmox o vCenter.

## 0.14.0 · Veeam, NAS y escáner completo

24 de diciembre de 2026

- **Veeam**: trabajos de copia, historial y espacio libre de los repositorios.
- **NAS Synology y QNAP**: usuario y luego contraseña, rellenados página tras página.
- **Panel Herramientas** junto a Conexiones.
- **Escáner de red**: varios rangos a la vez, puertos habituales o los 65.535.
- **Clic derecho en el vacío** de la columna izquierda: nueva conexión o nueva carpeta.
- **Corregido**: el botón claro/oscuro vuelve a tu último tema, también el OLED.

## 0.13.0 · Pantalla limpia y registro técnico

23 de diciembre de 2026

- **Registro técnico**: acciones, conexiones, cortes, errores y cierres inesperados, con la hora.
- **Corregido**: textos cortados o superpuestos en unas diez pantallas, tipos de ficha imposibles de elegir en una ventana pequeña, pestaña abierta fuera de la pantalla.

## 0.12.0 · Menos cuentas repetidas

23 de diciembre de 2026

- **Agrupar las cuentas**: las fichas con la misma cuenta pueden compartirla.
- **Restaurar una copia de seguridad** de la fecha elegida.
- **Host de salto SSH**: pasar por un servidor para llegar a los que oculta, por SSH, RDP o web.
- **Entrada en grupo**: el mismo comando enviado a varias sesiones SSH.
- **Corregido**: menú del clic derecho oculto tras un escritorio RDP, suspensión que se activaba pese a la opción.

## 0.11.0 · Menos pestañas muertas

23 de diciembre de 2026

- **La pestaña se cierra** cuando cierras la sesión, en RDP y en SSH.
- **Reconexión automática** tras un corte de red, cinco intentos como máximo.
- **VPN del cliente**: abierta antes de la conexión, cortada tras la última sesión.
- **Estado en directo**: un punto en cada ficha indica si el servidor responde.
- **Comparar dos escaneos** de red, con exportación CSV.
- **Bóveda**: bloqueada a la vez que Windows, con plazo ajustable.
- **Animaciones** breves, que se pueden desactivar.

## 0.10.0 · Hipervisores y wiki

23 de diciembre de 2026

- **Proxmox, vCenter y ESXi**: lista de máquinas, consola, inicio, parada e instantáneas.
- **Wiki**: F1 abre la ayuda ilustrada, sin conexión a Internet.
- **Certificado de las páginas web**: una opción por ficha evita el aviso de una iLO o una iDRAC.

## 0.9.0 · Una cuenta por cliente

22 de diciembre de 2026

- **Cuentas compartidas**: una contraseña cambiada una sola vez para varias fichas.
- **Ajustes de la carpeta**: cuenta, dominio, puerta de enlace y opciones RDP que usan sus fichas.
- **Registro de conexiones**: quién, cuándo y cuánto tiempo, con exportación CSV.
- **Comandos SSH**: un botón por comando encima del terminal.
- **Informe de contraseñas**: débiles, o sin cambios desde hace más de un año.
- **Retirado**: el aviso de actualización de la 0.8, que volvió con otra forma en la 0.17.

## 0.8.0 · Aviso de actualización

22 de diciembre de 2026

- **Aviso de actualización** abajo a la izquierda, junto al número de versión.

## 0.7.0 · Grupos de inicio

22 de diciembre de 2026

- **Primer inicio**: una página presenta Hublot y un asistente recupera las fichas de Remote Desktop Manager.
- **Grupos de inicio**: todas las fichas de una intervención abiertas de golpe.
- **Plantillas** del multi-ping y del escáner, para repetir una comprobación con un clic.
- **Benchmark explicado**, y cinco optimizaciones a elegir.
- **Ajustes** ordenados por categorías, Herramientas de red rediseñadas, versión visible abajo a la izquierda.
- **Corregido**: columna izquierda que se movía sola, temperatura ausente de la barra inferior.

## 0.6.0 · iLO, iDRAC y revisión completa

22 de diciembre de 2026

- **iLO e iDRAC**: abiertas en una pestaña, con las credenciales rellenadas.
- **Navegador por ficha web**: Hublot, el de Windows, Chrome, Edge o Firefox.
- **Más rápido**: con 5.000 fichas, una imagen se dibuja en 0,8 ms en lugar de 61,6 ms.
- **Corregido**: cambio de nombre con F2, atajos del terminal y de VNC, contraseña copiada guardada en el historial de Windows, copias detenidas con la ventana minimizada.

## 0.5.0 · Sin ningún otro programa

22 de diciembre de 2026

- **SSH integrado**, con la huella del servidor comprobada antes de cualquier contraseña.
- **Archivos SFTP** junto al terminal.
- **VNC y PowerShell remoto** en una pestaña.
- **Contraseñas de RDM** recuperadas en la bóveda, en el mismo PC.
- **Una sola pestaña por ficha**: un clic muestra la ficha, un doble clic abre la sesión.
- **Retirado**: los lanzadores de PuTTY, WinSCP, MobaXterm y de las demás herramientas externas.

## 0.4.0 · Las sesiones en la ventana

22 de diciembre de 2026

- **RDP y SSH en una pestaña**, con zonas en paralelo.
- **Navegador integrado** para las páginas web.
- **Bitwarden**: credenciales de las fichas y relleno de páginas.
- **Copias de seguridad programadas** en varias carpetas, con comprobación.
- **Archivos RDP** importados y exportados sin pérdidas.
- **Once temas**, icono y color por ficha y por carpeta.
- **Impedir la suspensión** mientras Hublot esté abierto.

## 0.3.0 · Opciones RDP y herramientas de red

21 de diciembre de 2026

- **Opciones RDP completas**: pantalla, recursos locales, programas, puerta de enlace.
- **Multi-ping**: estadísticas, curvas y exportación CSV.
- **Escáner de red**: nombre, dirección MAC, fabricante y puertos abiertos.
- **Benchmark** del PC, con seis pruebas y una puntuación.

## 0.2.0 · Relais pasa a ser Hublot

21 de diciembre de 2026

- **Nuevo nombre**, nuevo logotipo, temas claro y oscuro.
- **Interfaz con pestañas**: árbol, favoritos, recientes y paleta Ctrl+K.
- **Importar desde Remote Desktop Manager**, con vista previa y duplicados.
- **Barra inferior**: procesador, memoria, disco y red.
- **Seguridad**: portapapeles borrado tras 30 segundos, direcciones comprobadas antes de cada inicio.

## 0.1.0 · El punto de partida

21 de diciembre de 2026

- **Relais**, el primer nombre de Hublot: un solo exe, sin instalación ni permisos de administrador.
- **Libreta de conexiones**: RDP, SSH, VNC, web y PowerShell, ordenadas en carpetas, con búsqueda y favoritos.
- **Bóveda cifrada** con una contraseña maestra, en un archivo junto al exe.
- **Primeras herramientas**: ping, puertos, DNS, Wake-on-LAN, subred y generador de contraseñas.
