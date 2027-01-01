# Telnet y puerto serie

Para la consola de un switch, un router o un autómata. El [terminal](ssh.md) es el mismo que en SSH: copiar, pegar, comandos guardados y envío a varios servidores.

> Solo se ha probado con servidores y puertos **simulados**, consulta [Qué se ha probado](fiabilite.md).

## Telnet

![Una sesión Telnet, con su advertencia](../img/es/telnet.png)

> Telnet no cifra nada: la contraseña y los comandos circulan en claro. Usa SSH en cuanto el equipo lo ofrezca y deja Telnet para la red local o una VPN.

- Puerto 23, se puede cambiar en la ficha.
- **De forma predeterminada, escribes tú las credenciales.** Una casilla de la ficha pide a Hublot que las envíe cuando el equipo las solicite.
- Hublot las envía una sola vez. Si se rechazan, nunca vuelve a enviarlas por su cuenta, para no bloquear la cuenta. En cuanto pulsas una tecla, te deja el control.
- Las preguntas que reconoce están en inglés y en francés: «login:», «Password:», «Mot de passe :». En caso de duda, Hublot no envía nada.
- `exit` deja la pestaña abierta: Telnet no dice quién ha cerrado la sesión.

## Puerto serie

![La consola serie de un switch](../img/es/serie.png)

Conecta el cable o el adaptador USB y elige el puerto en la ficha. La lista muestra los que ve Windows.

| Ajuste | Predeterminado |
|---|---|
| Velocidad | 9600 baudios |
| Bits de datos | 8 |
| Paridad | Ninguna |
| Bits de parada | 1 |
| Control de flujo | Ninguno |

- **Break**, encima del terminal, envía la señal que interrumpe el arranque de muchos equipos de red.
- Un puerto solo admite un programa a la vez. «COM3 ya está en uso»: cierra PuTTY o la otra pestaña y vuelve a conectar.
- Si el cable está desconectado, Hublot lo dice y lo vuelve a intentar unas cuantas veces.
- Los caracteres ilegibles casi siempre se deben a una velocidad incorrecta.
