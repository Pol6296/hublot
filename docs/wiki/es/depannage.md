# Solución de problemas

Si una conexión falla, empieza por **[Diagnosticar](diagnostic.md)** en la ficha. Para lo demás, abre **Menú › Registro técnico**, filtro **Errores y fallos graves**, consulta [Registros](journal.md).

| Problema | Qué comprobar |
|---|---|
| Hublot pide una contraseña en cada conexión | La ficha no tiene contraseña en la bóveda. Tras importar de RDM, hay que [recuperarlas](import.md) |
| La bóveda se vuelve a cerrar a menudo | Ajusta el plazo en **Ajustes › Contraseñas** |
| La pestaña se cierra cuando me desconecto | Es intencionado. Desmárcalo en **Ajustes › Conexiones** |
| Hublot no se reconecta solo | Solo lo hace tras un corte de red, nunca tras un rechazo, consulta [RDP](rdp.md) |
| La VPN no se abre | Conéctala una vez desde Windows guardando la contraseña, consulta [Clientes](clients.md) |
| Ficha OpenVPN: «no está instalado», o perfil no encontrado | Hace falta OpenVPN GUI, con el perfil ya importado, consulta [OpenVPN](openvpn.md) |
| Ficha OpenVPN: se queda en «Conectando» | OpenVPN GUI quizá está esperando tu usuario: mira su ventana |
| Una ficha RDP se abre en mstsc | Usa una opción que la pestaña no gestiona, consulta [RDP](rdp.md) |
| SSH: la clave del servidor ha cambiado | Comprueba que el servidor se ha reinstalado y después `ssh-keygen -R nom-du-serveur` |
| Host de salto: «no permite los saltos» | El bastión tiene `AllowTcpForwarding no` en su configuración SSH |
| No se puede crear el túnel | Abre primero la ficha del bastión sola, consulta [SSH](ssh.md) |
| SSH: ningún método aceptado | El servidor rechaza la contraseña y tus claves. Comprueba su configuración |
| La página web se queda en blanco | Ábrela con el botón del navegador. En Windows 10 puede faltar WebView2 |
| «La conexión no es privada» | Certificado autofirmado. Puedes aceptarlo en la ficha, consulta [Páginas web](web.md) |
| Se rechaza el relleno automático | La dirección de la página es distinta de la de la ficha, consulta [Páginas web](web.md) |
| Proxmox o vCenter: certificado cambiado | Es normal tras una renovación. Si no, no lo aceptes |
| Una VM no tiene dirección | El agente QEMU o VMware Tools no está activo en la máquina |
| Se rechaza una acción en una VM | La cuenta no tiene permiso, consulta [Proxmox](proxmox.md) y [vCenter](vcenter.md) |
| Un host no responde al ping | Puede que su firewall bloquee el ping. Prueba un puerto |
| El escáner no da la dirección MAC | El equipo está detrás de un router |
| Los iconos de la ventana están mal colocados | Menú › Disposición › Restablecer disposición |
| El PC se suspende de todos modos | Marca **Ajustes › Sistema › Suspensión** y consulta [Ajustes](reglages.md) para los casos que Windows se reserva |
| Windows dice que Hublot dejó de funcionar al cerrarse | No se pierde nada: todo se guarda antes. Abre el [registro técnico](journal.md): sus últimas líneas «Fermeture» indican en qué paso ocurrió |
| Hublot dice que no se cerró con normalidad | El [registro técnico](journal.md) muestra lo que pasó antes, y la causa si se conoce |
| La libreta es ilegible o se ha perdido | **Ajustes › Copias de seguridad › Restaurar una copia…** |
| «Tu libreta está cifrada», y se rechaza la bóveda | `vault.bin` y `data.json` deben venir de la misma carpeta. Si no, restaura una [copia de seguridad](sauvegardes.md) |
| La barra inferior avisa sobre una copia de seguridad | Haz clic en ella: la línea **Verificación** indica el motivo |
| La actualización falla | Hublot dice por qué, y se mantiene la versión instalada. Su carpeta debe permitir escritura, y GitHub debe estar accesible. Si no, sustituye `hublot.exe` a mano |
| La libreta está en solo lectura | Viene de una versión de Hublot más reciente |
