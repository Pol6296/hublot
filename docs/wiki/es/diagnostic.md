# Diagnóstico de una conexión

Cuando una ficha no se conecta, **Diagnosticar** busca dónde se atasca. El botón está en la ficha, en el menú del clic derecho del árbol y encima de una sesión fallida (**Buscar la causa**).

![El diagnóstico de una ficha](../img/es/diagnostic.png)

| Paso | Qué se comprueba |
|---|---|
| Nombre (DNS) | El nombre da una dirección |
| Red | La máquina responde al ping |
| Puerto | El puerto acepta una conexión, la rechaza o no responde |
| Servicio | RDP, SSH y VNC: el que responde es de verdad el servicio correcto |
| Certificado | Páginas web e hipervisores: reconocido por Windows, aceptado o cambiado |
| Clave del servidor | SSH: conocida, desconocida o cambiada |
| Autenticación | Hay una contraseña lista, falta, o está en una bóveda cerrada |

Cada paso dice lo que se ha **constatado**. Cuando Hublot supone una causa, escribe «probablemente» y propone qué comprobar.

- **Detener** interrumpe la búsqueda. Lo que ya se ha constatado sigue en pantalla.
- En una ficha [OpenVPN](openvpn.md), los pasos son el cliente, el perfil y después el estado leído en el registro.
- **No se envía ninguna contraseña.** Un intento más podría bloquear la cuenta. Por eso, un rechazo de credenciales viene del último intento de conexión, no del diagnóstico.
- Detrás de un host de salto SSH o de una puerta de enlace RDP, solo se comprueba ese primer servidor. La máquina final no se ve desde aquí.
- Un ping sin respuesta no demuestra nada: muchos firewalls lo bloquean.
- **Trazar la ruta** muestra por qué routers pasa la conexión, consulta [Herramientas de red](outils.md).
- **Copiar el resultado** da un texto sin contraseñas, con las acciones propuestas, para pegarlo en un ticket. Contiene el nombre y la dirección del servidor.
