<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/shortcnt-mono-dark.svg">
  <img src="../assets/brand/shortcnt-mono-light.svg" alt="Shortcnt" width="360">
</picture>

# Guía para Windows 11 x64

## Primer uso

Descarga uno de los dos archivos de la sección **Assets** en [GitHub Releases](https://github.com/nzvvr/shortcnt/releases). Las versiones alfa son de prueba y todavía no tienen firma digital.

Si Windows muestra «Windows protegió su PC», [SmartScreen](https://learn.microsoft.com/es-es/windows/apps/package-and-deploy/smartscreen-reputation) puede estar avisando de que aún no reconoce al editor o al archivo. Para comprobar la descarga, compara el resultado de `Get-FileHash .\shortcnt-windows-x64-setup.exe -Algorithm SHA256` con la línea del instalador en `SHA256SUMS.txt` de esa misma versión. La coincidencia verifica la integridad del archivo respecto al listado. No acredita al editor. Si el valor difiere o Defender identifica una amenaza, detén la instalación.

1. Ejecuta `shortcnt-windows-x64-setup.exe` y elige **Español** o **English** arriba a la derecha. Pulsa **Instalar Shortcnt**. Cuando termine, pulsa **Abrir Shortcnt** o ábrelo desde Inicio. La instalación se guarda en `%LOCALAPPDATA%\Programs\Shortcnt` sin pedir permisos de administrador. Los perfiles nuevos usan el idioma elegido. Los existentes conservan su preferencia. Si prefieres la versión portable, extrae `shortcnt-windows-x64.zip` en una carpeta estable y ejecuta `shortcnt.exe`.
2. En la primera apertura puedes escribir tu nombre. Es opcional y solo se guarda en este equipo.
3. Elige **Solo buscador** para usar Shortcnt sin IA. Si eliges **Usar Agentes**, Shortcnt busca Codex y Claude Code. Elige **OpenAI** o **Anthropic** para instalar el cliente que falte e iniciar sesión. Con **Omitir por ahora** puedes conectar tu cuenta más tarde desde **Configuración → Proveedores de Agentes**.
4. Elige **Atajo del buscador** y, si activaste Agentes, **Atajo de agentes**. Pulsa Ctrl o Alt junto con una letra, un número o Espacio. Puedes añadir Mayús. Retroceso y Supr eliminan un atajo. También puedes elegir si Shortcnt se inicia con Windows.
5. Pulsa **Finalizar y abrir el buscador**. Si dejaste los atajos sin asignar, abre Shortcnt desde la bandeja. Pulsa Ctrl + coma para elegir las carpetas que quieras incluir en la búsqueda.

Si cierras el asistente, Shortcnt vuelve al paso guardado. Al actualizar se conservan tus preferencias. Desde **Configuración → Configuración inicial** puedes repetir el proceso, cambiar tu nombre o activar y desactivar Agentes. **Solo buscador** oculta los controles de Agentes y desactiva su atajo. Tus chats y la cuenta conectada se conservan.

## Actualizar Shortcnt

Si partes de la alpha.4, abre el instalador nuevo. Si Shortcnt sigue en ejecución, haz clic derecho en su icono junto al reloj, elige **Salir** y pulsa **Reintentar**. Conserva tu instalación anterior y tus archivos de perfil hasta que termine. En **Configuración** puedes comprobar la versión activa.

Para las siguientes actualizaciones, abre **Configuración → Buscar actualizaciones**. Al seleccionarlo se consulta GitHub y se descarga el instalador más reciente compatible en segundo plano. Las versiones estables omiten las versiones de prueba. En una copia portable se abre la página de descargas.

- **Actualizar y reiniciar** guarda los ajustes, las preferencias, las conversaciones y los borradores, cierra Shortcnt y lo vuelve a abrir después de instalar.
- **Actualizar al salir** queda activado para esta sesión. Elige **Salir** en la bandeja para instalar sin volver a abrir Shortcnt. Puedes desactivar la opción antes de salir. Esc solo oculta el panel.

Termina las tareas activas y responde las preguntas pendientes antes de continuar. Si falla el guardado, la aplicación sigue abierta. El instalador reintenta los bloqueos temporales y conserva un respaldo hasta comprobar el registro de la instalación. Si falla, consulta el último intento con PowerShell.

~~~powershell
Get-Content "$env:LOCALAPPDATA\Shortcnt\update.log" -Tail 12
~~~

El registro muestra la operación y, cuando está disponible, el código de Windows. Si se detecta un bloqueo, puede incluir identificadores de los procesos que usan el archivo. Si el instalador avisa que no pudo restaurar todo, conserva la carpeta de respaldo dentro de la instalación.

## Uso diario

Escribe en la barra de búsqueda situada sobre la barra de tareas. Los resultados aparecen en una tarjeta independiente que crece hacia arriba. Si dejas el campo vacío y no tienes favoritos ni aplicaciones frecuentes, solo verás la barra.

Los iconos de Hairline UI vienen integrados en la barra de búsqueda, las acciones y los ajustes. La estrella junto a un resultado indica que está entre tus favoritos.

Shortcnt usa los iconos de Papirus para las aplicaciones que reconoce, las carpetas y los tipos de archivo habituales. Si falta un icono, muestra el de Windows. En la versión portable, conserva la carpeta `papirus` junto a `shortcnt.exe`. Los iconos del escritorio y del Explorador se mantienen intactos.

| Escribe o pulsa | Qué ocurre |
| --- | --- |
| Atajo del buscador, por ejemplo Alt + Espacio | Muestra u oculta el panel en la parte inferior del monitor activo, centrado sobre la barra de tareas |
| `ws` | Busca WhatsApp si está instalado |
| `vsc` | Busca Visual Studio Code |
| `informe` | Busca aplicaciones, nombres de archivos y carpetas |
| `12*3` | Muestra 36 y permite copiarlo con Enter |
| `sqrt(144)` y `sin(pi/2)` | Calcula 12 y 1, respectivamente |
| `200*15%` | Calcula el 15 % de 200 |
| ↑ o ↓ | Selecciona otro resultado |
| Alt + número | Ejecuta el resultado que muestra ese atajo si activaste la selección rápida |
| Ctrl + K o clic derecho | Muestra acciones para el elemento |
| Esc | Vuelve del menú o cierra el panel |

Si varias aplicaciones coinciden con `ws`, selecciona WhatsApp y pulsa Enter. Shortcnt aprende de tus elecciones. Para asegurar que siempre quede primero para esa búsqueda, utiliza **Fijar para esta búsqueda**. Los favoritos aparecen también cuando el campo está vacío.

Para abrir un resultado directamente, pulsa **Ctrl + coma**, activa **Selección rápida** con Enter y vuelve con Esc. Si junto a WhatsApp aparece `Alt+2`, pulsa **Alt + 2** para abrirlo. Las teclas se reasignan a las filas visibles al desplazarte y se omiten los dos atajos globales. Los números solos se escriben normalmente, incluso en `mp3` o `12*3`. La opción viene desactivada y se guarda en `config.toml` como `quick_select`.

El menú de acciones permite copiar rutas, abrir la ubicación y ejecutar aplicaciones compatibles como administrador. Windows gestiona la elevación de privilegios. Shortcnt funciona con permisos de usuario.

La calculadora admite coma y punto decimal, potencias con `^`, raíces, porcentajes, logaritmos y trigonometría en radianes. El porcentaje funciona como división por cien. Para sumar un 15 % a 200 escribe `200*(1+15%)`.

## Agentes en la versión alfa

1. Usa tu **Atajo de agentes** para cambiar de panel. Si aún no lo has asignado, elige **Configuración → Abrir Agentes** o usa el menú de la bandeja. En la barra inferior de Configuración aparece la versión activa. Si ves «Atajo global», sal de la copia anterior desde la bandeja antes de abrir la actual.
2. En **Configuración → Proveedores de Agentes** selecciona **OpenAI** para Codex o **Anthropic** para Claude Code. Si falta el cliente, la opción muestra el tamaño de la descarga. Al seleccionarla, Shortcnt comprueba el tamaño y SHA-256 antes de activar el paquete. Inicia sesión en el cliente oficial y completa el acceso en el navegador. Para elegir el modelo escribe `@agente` en el chat.
3. Puedes conversar **Sin proyecto** o abrir **Proyectos → Crear nuevo proyecto**, elegir una carpeta y guardar el nombre. Elige **Solo lectura** o **Proponer cambios** para pedir una propuesta en texto. Ambos modos solicitan acceso de solo lectura. Al quitar un proyecto de la lista, la carpeta permanece en el disco.
4. Escribe una consulta y pulsa Enter. Mayús + Enter añade una línea. Puedes ocultar el panel y seguir usando el buscador mientras llega la respuesta. Usa el botón de detener para interrumpirla. Claude Code hace sus preguntas como texto y puedes responder con el mensaje siguiente. Si Codex solicita una aclaración, el atajo de agentes abre la última pregunta pendiente. Elige una opción o escribe tu respuesta. Al salir de Shortcnt se interrumpen las tareas en curso.

| Acceso | Acción |
| --- | --- |
| `+` o `@` | Abrir comandos y contexto |
| `@nuevo` o Ctrl + N | Empezar otra conversación |
| `@proyecto`, `@chats`, `@pendientes` | Elegir un proyecto, volver a un chat o responder una pregunta |
| `@agente`, `@contexto` | Elegir proveedor y modelo o revisar permisos |
| `/estado`, `/modelo`, `/razonamiento`, `/velocidad` | Consultar o ajustar la sesión según las opciones del modelo |
| ← y → | Cambiar de chat con el campo vacío |
| ↑ y ↓ | Cambiar de mensaje con el campo vacío o recorrer un menú |
| Alt + flecha | Navegar sin perder el borrador |
| Esc | Volver o esconder el panel |

### Continuar con otro proveedor

Abre `@agente` y selecciona el otro proveedor y un modelo. Cuando ya hay intercambios completos, **Nuevo chat sin historial** mantiene el proyecto sin copiar mensajes. **Continuar con este contexto** prepara un extracto para el siguiente envío. Para leerlo o descartarlo, elige **Revisar contexto del próximo mensaje** o entra en `@contexto` y selecciona **Revisar contexto pendiente**. Incluye hasta seis intercambios completos del chat actual, con un máximo de 12 000 bytes. Revisa el extracto si pegaste información privada en el chat. Los borradores y las respuestas interrumpidas quedan fuera. Vuelve al original mediante `@chats`.

Claude Code se ejecuta en segundo plano con su [interfaz oficial](https://code.claude.com/docs/en/headless). Shortcnt necesita una versión con `--restricted`, probada con 2.1.352. Sin proyecto deshabilita las herramientas. Con proyecto habilita lectura y búsqueda. La cuenta y los límites dependen de la configuración de Claude Code. Si también usas claves API, revisa el [método de autenticación](https://code.claude.com/docs/en/authentication) antes de enviar mensajes.

**Privacidad.** El buscador sigue siendo local. Al usar Agentes, los mensajes y el contexto pertinente pueden enviarse al proveedor elegido. Shortcnt guarda las conversaciones, las rutas de proyectos y los borradores en texto sin cifrar en `%LOCALAPPDATA%\Shortcnt\agents.json`. Codex gestiona la sesión y sus propios datos en `%LOCALAPPDATA%\Shortcnt\codex`. Claude Code conserva sus sesiones en su propio perfil. Los chats de otras aplicaciones quedan fuera del historial de Shortcnt.

Para eliminar los datos locales de Agentes, entra en **Modelo → Proveedor → Configuración de proveedores**, cierra la sesión de ChatGPT, sal de Shortcnt y borra `agents.json` y las carpetas `codex` y `claude` de ese perfil. Esto conserva los datos externos de Claude Code. Cerrar sesión por sí solo conserva los mensajes locales.

## Actualizar o desinstalar

**Si vienes de Kuickey**, ciérralo desde la bandeja antes de abrir Shortcnt. El instalador reemplaza la instalación predeterminada y actualiza su entrada de inicio automático. Si usabas la versión portable, extrae el nuevo ZIP y abre `shortcnt.exe`. En el primer inicio, Shortcnt copia la configuración, los favoritos y las fijaciones desde `%LOCALAPPDATA%\Kuickey` y conserva los archivos originales.

- Si usaste el **instalador**, sal de Shortcnt desde la bandeja del sistema y ejecuta el nuevo instalador. **Actualizar Shortcnt** muestra el cambio de versión. **Reinstalar Shortcnt** vuelve a instalar la misma versión. Si la versión registrada es más reciente o no se puede verificar, el instalador se detiene sin modificar los archivos, incluso en modo silencioso (`/S`).
- Para desinstalar, abre **Configuración → Aplicaciones → Aplicaciones instaladas** en Windows, busca Shortcnt y selecciona **Desinstalar**. Se elimina el inicio automático si corresponde a esa instalación.
- Si usaste el **ZIP portable**, desactiva el inicio automático en Shortcnt y sal desde la bandeja antes de mover o borrar la carpeta extraída.

Ambas versiones comparten los ajustes y favoritos en `%LOCALAPPDATA%\Shortcnt`. Se conservan al actualizar y desinstalar.

## Crear los paquetes desde el código fuente

En Windows, instala Rust mediante rustup, las herramientas de C++ de Visual Studio y el SDK de Windows con `fxc.exe`. Rustup selecciona la versión del compilador indicada en `rust-toolchain.toml`. Para crear solo el ZIP, ejecuta `.\scripts\package.ps1` desde la raíz del repositorio en Developer PowerShell.

Para generar ambos paquetes en `dist`, instala también [NSIS](https://nsis.sourceforge.io/) 3.10 o posterior y las herramientas de MSVC para x86 y x64. NSIS carga la ventana Ocaso en un proceso de 32 bits. Shortcnt sigue siendo una aplicación de 64 bits.

```powershell
rustup target add i686-pc-windows-msvc
.\scripts\package.ps1 -Installer
```

## Datos y solución de problemas

- **Si sigues viendo la versión anterior**, haz clic derecho en el icono de Shortcnt junto al reloj de Windows y elige **Salir**. Si el icono está oculto, despliega la flecha de la bandeja. Esc solo oculta el panel. Pulsa **Reintentar** en el instalador. Si tu instalador solo ofrece **Cerrar**, vuelve a ejecutarlo después de salir de Shortcnt. Comprueba la versión de destino al pie de la ventana y elige **Actualizar Shortcnt**. Después de abrirlo, puedes comprobar la versión y la ruta en PowerShell con `Get-Process shortcnt | Select-Object ProductVersion, Path`.
- Shortcnt guarda los ajustes en `%LOCALAPPDATA%\Shortcnt\config.toml` y las preferencias en `preferences.toml`. El índice de archivos se reconstruye en memoria. No se indexa el contenido de los documentos.
- **Borrar preferencias aprendidas** conserva tus favoritos y fijaciones manuales. Para borrar todos los datos, desactiva el inicio automático, sal desde la bandeja y elimina la carpeta local de Shortcnt. Si migraste desde Kuickey, elimina también su carpeta de datos para evitar que vuelva a importarse.
- Si una aplicación nueva no aparece, utiliza **Actualizar índice** en la bandeja. Revisa también los permisos de las carpetas. Los archivos de nube marcados como puntos de reanálisis pueden quedar excluidos.
- Al abrir una aplicación se oculta el panel. Vuelve a pulsar el atajo del buscador para comprobar que responde. Si necesitas reiniciar Shortcnt, revisa si `shortcnt.exe` sigue en el Administrador de tareas. Si se produjo un fallo interno de Rust, `%LOCALAPPDATA%\Shortcnt\last-panic.log` guarda la versión, la hora Unix, el tipo de hilo y la ubicación en el código. El archivo se reemplaza con cada fallo y no contiene búsquedas ni rutas personales. Si falta o la hora no coincide, busca `shortcnt.exe` en el Visor de eventos de Windows, en **Registros de Windows → Aplicación**. Anota el módulo con errores y el código de excepción.
- Si un TOML es inválido, Shortcnt conserva el original con el sufijo `invalid-<fecha>.toml` antes de recuperar los valores iniciales de ese archivo. Si no puede leer el perfil o guardar la copia, detiene el inicio. Revisa los permisos y el espacio disponible antes de volver a abrirlo.
- El arranque con Windows está desactivado inicialmente. Si lo activas, Shortcnt se inicia oculto. Desactívalo antes de mover el ejecutable.

## Validación en Windows

Usa el mismo equipo, las mismas carpetas y cargas comparables. Ejecuta un launcher por vez, espera a que termine la indexación y deja el panel oculto. Comprueba que usas la versión de distribución de Shortcnt. El script mide el proceso principal durante 60 muestras. Informa la memoria privada residente media en MiB y el porcentaje de CPU de toda la máquina utilizado por el proceso.

En el repositorio, ejecuta el primer comando con Flow activo. Si utilizas el ZIP, el script está junto al ejecutable y puedes omitir `scripts\`.

```powershell
$flow = .\scripts\measure.ps1 -ProcessName Flow.Launcher
$flow
```

Sal de Flow y de cualquier instancia abierta de Shortcnt. Desde la carpeta que contiene el ejecutable, inicia una sesión de medición. Si existen registros previos, el siguiente ejemplo los archiva.

```powershell
$log = Join-Path $env:LOCALAPPDATA 'Shortcnt\timings.csv'
if (Test-Path -LiteralPath $log) {
    Move-Item -LiteralPath $log -Destination "$log.$([DateTime]::UtcNow.Ticks)"
}
$env:SHORTCNT_BENCH = '1'
Start-Process .\shortcnt.exe
Remove-Item Env:SHORTCNT_BENCH
```

Haz al menos 30 aperturas con el atajo y 30 búsquedas variadas. Oculta el panel y ejecuta en la misma sesión de PowerShell, desde el repositorio o ajustando la ruta al script.

```powershell
.\scripts\measure.ps1 -BaselineMiB $flow.PrivateWorkingSetMiB
```

Los tiempos son aproximaciones internas hasta el siguiente ciclo gráfico de GPUI. Se registran aperturas y actualizaciones de consultas no vacías. También se mide el inicio hasta el primer ciclo gráfico y el tiempo dedicado a indexar aplicaciones y archivos. El script calcula el percentil 95 de las muestras del archivo. No mide el retardo físico del monitor. Sal y vuelve a abrir Shortcnt para detener el registro.

| Indicador | Objetivo |
| --- | --- |
| Memoria privada en reposo | Reducirla un 50 % frente a Flow como meta de optimización |
| CPU en reposo | Cercana al 0 % |
| Apertura habitual | Percentil 95 inferior a 100 ms |
| Actualización de búsqueda | Percentil 95 inferior a 50 ms |

### Pruebas funcionales

- Selecciona Anthropic, envía una pregunta, oculta el panel y vuelve a abrirlo. Comprueba que la respuesta aparece en el chat y que no se abre una consola. Reinicia Shortcnt y comprueba que puedes continuar la sesión. Prueba detener una respuesta y navegar a otra conversación.
- Cambia entre Codex y Claude Code en ambos sentidos. Verifica que el chat original conserva su borrador y que la vista previa excluye turnos interrumpidos. Comprueba las opciones de continuar con contexto, descartarlo antes del envío y abrir un chat vacío.

- Sin Codex en el PATH, abre Agentes desde el buscador y desde Configuración. Comprueba que la descarga empieza solo al elegir OpenAI. Oculta y vuelve a abrir el panel, comprueba que el progreso continúa y verifica que se ofrece iniciar sesión al terminar. Reinicia Shortcnt y comprueba que no vuelve a descargar el paquete.

- Elige dos atajos distintos, intenta repetir uno y confirma que el anterior sigue funcionando. Prueba también con ambos desactivados desde la bandeja.
- En Agentes, abre Proyectos y comprueba que la primera fila permite volver, la segunda crea un proyecto y las demás muestran las opciones disponibles. El campo debe permanecer abajo con el borrador intacto.
- Abre dos chats y deja texto sin enviar en cada uno. Revisa las flechas, una respuesta larga y la reapertura tras reiniciar. Si llega una pregunta, asegúrate de poder responderla sin alterar el borrador del otro chat.

- Prueba el instalador sobre fondos claros y oscuros con escalas del 100 %, 125 %, 150 % y 200 %. Revisa las esquinas de la ventana, el selector de idioma, el botón principal y las tarjetas del lanzador. Usa Tab y Enter para comprobar el foco y las acciones.
- Instala Shortcnt en un perfil limpio y elige un idioma distinto al de Windows. Comprueba el título del asistente, el primer arranque y el desinstalador. Al actualizar, verifica que el selector recuerda tu elección y que cambiarla solo afecta al asistente y al desinstalador si ya tienes un perfil.
- Comprueba que el buscador y Agentes comparten el ancho, la tipografía, las tarjetas, las teclas y la selección morada en ambos temas. El icono de la bandeja debe seguir el tema de Windows. La cara superior de la tecla debe tener el mismo color que el contorno.
- Alterna entre un cálculo y una búsqueda con muchos resultados. Comprueba que el campo permanece fijo, que puedes desplazarte por la lista y que los clics en el espacio entre las tarjetas llegan a la ventana de atrás.
- Si actualizas desde Kuickey, revisa el atajo, los favoritos, las carpetas y el inicio automático. Comprueba que solo aparece Shortcnt en Inicio después de actualizar la instalación predeterminada.
- Abre una segunda instancia y comprueba que se reutiliza el mismo proceso. Prueba el atajo ocupado por otra aplicación y la recuperación desde la bandeja.
- Libera el atajo en la otra aplicación y vuelve a elegir la misma combinación en Shortcnt. Comprueba que funciona sin reiniciar y que pulsarlo mientras eliges carpetas deja los ajustes abiertos.
- Alterna entre ventanas y monitores con diferentes escalas. Confirma que puedes escribir inmediatamente, que Esc devuelve el foco y que el panel se oculta al hacer clic fuera.
- Abre programas clásicos y de Microsoft Store. Revisa duplicados, iconos, favoritos, fijaciones y ejecución elevada.
- Con el cliente de League of Legends abierto fuera de una partida, búscalo en Shortcnt y pulsa Enter. Vuelve a pulsar el atajo del buscador, escribe `12*3` y comprueba que Enter copia `36` sin reiniciar Shortcnt. Repite con un clic y verifica que una respuesta tardía no cierre la búsqueda siguiente.
- Crea, renombra y borra un archivo de prueba. Retira su carpeta de los ajustes durante una actualización y verifica que deja de aparecer. Comprueba que escribir rápidamente y pulsar Enter ejecuta la consulta actual.
- Escribe una consulta con varios resultados y pulsa ↓ y Enter de inmediato. Debe abrirse el segundo resultado. Si la lista cambia entre presionar y soltar el botón del ratón sobre un resultado, comprueba que el clic no abre el elemento que lo reemplazó.
- Prueba cálculos incompletos, división entre cero y copia al portapapeles. Verifica el idioma, el tema y el arranque después de reiniciar.
- Usa Shortcnt durante una semana con Flow desactivado. Anota las tareas que obliguen a volver a Flow, los fallos de foco y las regresiones de rendimiento.
