# Panel general

**Menú › Panel general** muestra una tarjeta por cliente: lo que Hublot ya sabe, y desde cuándo.

![El panel general](../img/es/tableau.png)

> Abrir esta página no envía nada por la red. Vuelve a leer lo que Hublot vio la última vez.

| Línea | De dónde viene la información |
|---|---|
| Servidores | El [estado en directo](clients.md), si está activado para la carpeta |
| Un hipervisor | La última lectura de su ficha [Proxmox](proxmox.md), [vCenter](vcenter.md) o [Hyper-V](hyperv.md) |
| Una iLO o una iDRAC | La última lectura del [estado del hardware](web.md), pedida desde su ficha |
| Un servidor Veeam | La última lectura de su ficha [Veeam](veeam.md) |
| Certificados | Los de las páginas web que han caducado o van a caducar, ver [Páginas web](web.md) |
| Últimas visitas | Las tres últimas conexiones con ese cliente |

## Leer los colores

- **Rojo**: un error constatado. Un servidor que no responde, una copia de seguridad fallida, un repositorio o un nodo sin conexión, un certificado caducado. La tarjeta se enmarca entonces en rojo.
- **Naranja**: una advertencia, un certificado que caduca en menos de 30 días, una lectura imposible o un dato de hace más de 24 horas.
- **Gris**: un dato ausente. «Sin lectura» o «Estado en directo no activado» no quieren decir que todo vaya bien.
- **Una máquina apagada** aparece en la lista sin contar como error: quizá esté apagada a propósito.

Cuando la última lectura falla, Hublot conserva la anterior con su antigüedad y muestra el motivo del fallo.

## Actualizar

Haz clic en el nombre del hipervisor, de la tarjeta iLO o iDRAC o del servidor Veeam y conéctate. Mientras su pestaña está abierta, sus cifras se actualizan, salvo en una tarjeta iLO o iDRAC, que solo se vuelve a leer cuando tú lo pides. Se guardan en `releves.json`, sin contraseñas.

## Qué es un cliente

**Un cliente =** elige el nivel de carpeta: principal, subcarpeta o automático. En automático, se salta una carpeta única como «Clients» que contenga todo lo demás.
