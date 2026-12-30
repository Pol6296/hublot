# Escáner de red

Encuentra los equipos de uno o varios rangos de direcciones y sus puertos abiertos.

![El escáner de red](../img/es/scanner.png)

> Escanea solo las redes que estén a tu cargo. Un escaneo puede disparar una alerta de seguridad.

## Rangos y puertos

Escribe tantos rangos como quieras, uno por línea, en IPv4: `192.168.1.0/24`, `10.0.0.1-10.0.0.50`, `10.0.0.1-50` o una sola dirección. Se escanean de una vez. Un escaneo admite 65 536 direcciones como máximo.

| Preajuste | Puertos |
|---|---|
| Rápido | 21, 22, 23, 25, 53, 80, 135, 139, 443, 445, 3389, 5900, 8080, 8443 |
| Web | 80, 443, 8000, 8008, 8080, 8443, 8888, 9443 |
| Windows | 135, 139, 445, 3389, 5985, 5986 |
| Puertos más usados | Un centenar: sistemas, servidores, bases de datos, NAS, copias de seguridad, hipervisores, impresoras, cámaras |
| Todos los puertos | 1 a 65535, en todos los rangos |

Con más de 1025 puertos, Hublot trabaja en dos fases: primero busca los equipos presentes y después comprueba todos los puertos de cada uno, cuatro equipos a la vez. Un firewall que no responde alarga el escaneo: cuenta hasta unos minutos por equipo. Un equipo que no responde ni al ping ni en un puerto habitual no se encuentra.

## Qué se mide

- Un equipo se encuentra si responde al ping **o** en uno de los puertos.
- El nombre viene del DNS inverso.
- La dirección MAC solo es visible en tu red local. El fabricante se deduce de ella, si figura en la pequeña tabla integrada.
- **Servicios**: versión de SSH, título de la página web… Hublot solo escribe en los puertos web; en los demás únicamente escucha.
- Se sondean 64 direcciones en paralelo. El tiempo de espera por puerto es de 300 ms al principio.

## Con el resultado

Cada línea permite crear una ficha, añadir el equipo al [multi-ping](multiping.md), comprobar sus 65 535 puertos o preparar un Wake-on-LAN. El tipo de la ficha se elige según los puertos: 3389 da RDP, 22 da SSH, 443 u 80 dan Web.

**Exportar (CSV)** guarda la tabla, y **Plantillas** conserva los rangos y los puertos para la próxima vez.

## Comparar dos escaneos

1. Al final de un escaneo, haz clic en **Guardar este escaneo** y elige el cliente.
2. En el siguiente escaneo, guárdalo también y haz clic en **Comparar…**.
3. Elige el escaneo de **antes** y el de **después**.

![La comparación de dos escaneos](../img/es/scans.png)

- Hublot muestra los equipos aparecidos y desaparecidos, los puertos abiertos y cerrados, y las direcciones que han cambiado.
- Un equipo se reconoce por su dirección MAC y, si no, por su IP. La última columna dice cuál se ha usado.
- Solo se comparan las direcciones y los puertos cubiertos por **los dos** escaneos. Un mensaje te avisa si son distintos.
- Los escaneos se guardan en `scans.json`, junto a la libreta, y siguen las [copias de seguridad](sauvegardes.md).
