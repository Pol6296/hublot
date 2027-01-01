# Páginas web, iLO e iDRAC

## Página web

La página se abre en una pestaña, con WebView2, el motor de Edge que ofrece Windows. Los botones permiten volver atrás, recargar, rellenar las credenciales o abrir la página en el navegador.

Las cookies y la caché están en `webview/`, junto a `hublot.exe`. Por eso una sesión web sigue abierta de una vez a otra.

## Relleno automático

Hublot rellena la página con el elemento [Bitwarden](bitwarden.md) vinculado y, si no, con la contraseña de la ficha. Solo lo hace si:

- la página está en la dirección de la ficha: mismo protocolo, mismo host, mismo puerto. Se acepta el paso de `http` a `https` en el mismo host;
- los campos están vacíos;
- es una página de inicio de sesión, con un solo campo de contraseña.

Hublot rellena, pero eres tú quien confirma, salvo en un [NAS](nas.md), donde inicia sesión hasta el final. El botón **Rellenar** repite la operación.

## La conexión no es privada

Esta advertencia aparece cuando Windows no reconoce el certificado del sitio. Es habitual en los iLO, iDRAC, routers e impresoras, cuyo certificado es autofirmado.

Para no volver a verla, abre la ficha con **Editar** y marca **Certificado › Abrir sin la advertencia**. La opción viene desactivada y se configura ficha por ficha.

- Hublot lee el certificado del sitio en cada apertura y acepta solo ese. Otro sitio con un certificado no válido sigue bloqueado.
- La página tiene su propio perfil en `webview/cert-…`: hay que iniciar sesión en él una primera vez.
- Un navegador externo mantiene su advertencia.

> La identidad del sitio ya no se verifica: alguien que desvíe la red podría recibir la contraseña rellenada. Reserva la opción para una red de confianza o una VPN.

## Fin del certificado

Hublot te avisa cuando el certificado de una página `https` caduca en menos de 30 días o ya ha caducado: una vez al día como máximo. La fecha también figura en la ficha y en el [panel general](tableau.md).

- La lee cuando la página se abre en una pestaña, y una vez al día para las fichas que responden al [estado en directo](clients.md).
- La conexión se corta en cuanto se recibe el certificado: no se pide ninguna página ni se envía ninguna credencial.
- Una página abierta detrás de un servidor SSH no se vigila.

## Detrás de otro servidor

Elige un servidor SSH en **Pasar por**: la página se abre como desde ese servidor, consulta [SSH](ssh.md). Tiene su propio perfil en `webview/via-…`: hay que iniciar sesión en él una primera vez.

## iLO e iDRAC

Estos dos tipos abren la página de una tarjeta de gestión HPE o Dell. Los formularios que aparecen tarde o dentro de un marco se esperan durante 20 segundos.

## Estado del servidor

![El estado de un servidor, leído desde su tarjeta iLO](../img/es/sante.png)

**Hardware**, en la ficha o con el clic derecho, lee en la tarjeta el estado del servidor: discos, RAID, fuentes de alimentación, ventiladores, temperaturas y memoria, con el modelo, el número de serie y el firmware. Los problemas aparecen siempre arriba.

- La lectura se hace **cuando tú la pides**, nunca sola. **Volver a leer** la actualiza. El [panel general](tableau.md) conserva el último resultado.
- Hublot solo lee: no cambia nada y cierra su sesión en la tarjeta al terminar.
- «No facilitado» quiere decir que la tarjeta no ha respondido nada. No es una avería.
- La primera vez, Hublot muestra la huella del certificado y no envía nada antes de que la aceptes.
- Una contraseña rechazada nunca se reenvía sola.
- Hace falta la interfaz **Redfish**, por HTTPS: iLO 4, 5 o 6, iDRAC 8 o 9. Una iLO 3 o una iDRAC 7 antigua no la tienen.

> Solo se ha probado con tarjetas **simuladas**, consulta [Qué se ha probado](fiabilite.md).

## Elegir el navegador

En la ficha, **Navegador** ofrece Hublot, Predeterminado de Windows, Chrome, Edge o Firefox. Fuera de Hublot el relleno es imposible: la contraseña se copia durante 30 segundos para que la pegues.
