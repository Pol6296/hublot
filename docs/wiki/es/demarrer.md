# Empezar

Hublot ordena tus conexiones remotas en un árbol y las abre en pestañas. Es un único archivo, `hublot.exe`, para Windows 10 y 11: no hay nada que instalar ni hacen falta derechos de administrador.

![Hublot: el árbol a la izquierda, la ficha de un servidor a la derecha, el estado del PC abajo](../img/es/accueil.png)

## Primera apertura

1. Guarda `hublot.exe` en una carpeta en la que tengas permiso de escritura. Hublot crea ahí sus archivos.
2. Ejecútalo y elige tu idioma entre los ocho disponibles. Después, una página presenta el programa y un asistente propone recuperar tus conexiones de Remote Desktop Manager (consulta [Venir de RDM](import.md)).
3. Crea tu primera ficha con **+ Nueva** o Ctrl+N, ponle un nombre y una dirección y pulsa **Guardar**.
4. Haz doble clic en la ficha del árbol: la sesión se abre en una pestaña.

![La página de bienvenida del primer arranque](../img/es/bienvenue.png)

## Palabras que conviene conocer

| Palabra | Qué es |
|---|---|
| Ficha | Una conexión: un nombre, una dirección, un tipo y sus ajustes |
| Libreta | Todas tus fichas, en `data.json` |
| Bóveda | Tus contraseñas cifradas, en `vault.bin` |
| Sesión | Una conexión abierta, en una pestaña |
| Carpeta | Casi siempre un cliente. `Clients/Acme` crea dos niveles |
| Cuenta compartida | Un usuario y una contraseña comunes a varias fichas |

## Mantenerse al día

Hublot avisa abajo a la izquierda cuando se publica una versión nueva y la instala si se lo pides. Los detalles están en [Archivos y seguridad](securite.md).

## Llevarte Hublot a otra parte

Copia la carpeta entera a una memoria USB o a otro PC. La bóveda se abre en cualquier sitio con tu contraseña maestra. El detalle de cada archivo está en [Archivos y seguridad](securite.md).

> Evita abrir la misma carpeta desde dos PC a la vez: gana el último que guarde.
