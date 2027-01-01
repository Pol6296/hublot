# Multi-ping

Vigila varios hosts de forma continua, como PingInfoView.

![El multi-ping](../img/es/multiping.png)

## Cómo se usa

1. Escribe los hosts, uno por línea, o añade la ficha seleccionada o toda su carpeta.
2. Ajusta el intervalo y el tiempo de espera.
3. **Iniciar**. Un clic en un encabezado ordena la tabla.

| Ajuste | Inicial | Límites |
|---|---|---|
| Intervalo | 5 s | 1 a 3600 s |
| Tiempo de espera | 1000 ms | 100 a 10 000 ms |
| Número de hosts | | 256 como máximo |

## Leer la tabla

- **Estado**: accesible, inestable (un fallo entre los últimos pings), inaccesible o aún sin ping.
- Tiempo del último ping, media, TTL, porcentaje de fallos, último éxito y último fallo.
- La **gráfica** muestra las 60 últimas respuestas.
- Tras tres fallos seguidos, el nombre se vuelve a resolver: la dirección puede haber cambiado.

**Exportar (CSV)** se abre directamente en Excel. **Restablecer los contadores** conserva los hosts.

## Recibir un aviso de caída

**Avisarme cuando un host se caiga o vuelva** está marcado al principio. Windows muestra una notificación, incluso con Hublot minimizado. Un clic en ella trae Hublot al frente, en el multi-ping.

- Una caída son tres pings perdidos seguidos después de al menos una respuesta. Un host que nunca ha respondido no se anuncia.
- Varios hosts afectados a la vez producen una sola notificación.
- La vigilancia se detiene al cerrar la pestaña o Hublot.

> El modo «No molestar» de Windows puede ocultar estas notificaciones.

## Plantillas

**Plantillas** guarda la lista y sus ajustes con un nombre, para volver a lanzarla con un clic.

> Un firewall puede bloquear el ping de una máquina que funciona. Comprueba entonces uno de sus puertos con las [herramientas de red](outils.md).
