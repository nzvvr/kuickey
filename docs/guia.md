<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/shortcnt-dark.svg">
  <img src="../assets/brand/shortcnt-light.svg" alt="Shortcnt" width="360">
</picture>

# Guía para Windows 11 x64

## Primer uso

Descarga uno de los dos archivos de la sección **Assets** en [GitHub Releases](https://github.com/nzvvr/kuickey/releases). Las versiones alfa son de prueba y todavía no tienen firma digital.

1. Ejecuta `shortcnt-windows-x64-setup.exe` y abre Shortcnt desde Inicio. Se instala en `%LOCALAPPDATA%\Programs\Shortcnt` para tu usuario sin pedir permisos de administrador. Si prefieres la versión portable, extrae `shortcnt-windows-x64.zip` en una carpeta estable y ejecuta `shortcnt.exe`.
2. Elige el atajo en Configuración. Si Flow Launcher ya usa Alt + Espacio, puedes conservarlo durante las pruebas y asignar otra combinación a Shortcnt. Usa Ctrl o Alt y una letra, un número o Espacio. También puedes incluir Mayús.
3. Baja hasta las carpetas sugeridas. Pulsa Enter sobre las que quieras incluir o elige **Añadir carpetas de búsqueda**. Todas están desactivadas al empezar. Las subcarpetas se incluyen automáticamente salvo enlaces y puntos de reanálisis.
4. Pulsa Esc para ir a la búsqueda. Puedes volver a Configuración con Ctrl + coma o desde el icono de la bandeja. Los ajustes se guardan al cambiarlos.

## Uso diario

Escribe en la barra de búsqueda situada sobre la barra de tareas. Los resultados aparecen en una tarjeta independiente que crece hacia arriba. Si dejas el campo vacío y no tienes favoritos ni aplicaciones frecuentes, solo verás la barra.

Los iconos de Hairline UI vienen integrados en la barra de búsqueda, las acciones y los ajustes. La estrella junto a un resultado indica que está entre tus favoritos.

Shortcnt usa los iconos de Papirus para las aplicaciones que reconoce, las carpetas y los tipos de archivo habituales. Si falta un icono, muestra el de Windows. En la versión portable, conserva la carpeta `papirus` junto a `shortcnt.exe`. Los iconos del escritorio y del Explorador se mantienen intactos.

| Escribe o pulsa | Qué ocurre |
| --- | --- |
| Alt + Espacio | Muestra u oculta el panel en la parte inferior del monitor activo, centrado sobre la barra de tareas |
| `ws` | Busca WhatsApp si está instalado |
| `vsc` | Busca Visual Studio Code |
| `informe` | Busca aplicaciones, nombres de archivos y carpetas |
| `12*3` | Muestra 36 y permite copiarlo con Enter |
| `sqrt(144)` y `sin(pi/2)` | Calcula 12 y 1, respectivamente |
| `200*15%` | Calcula el 15 % de 200 |
| ↑ o ↓ | Selecciona otro resultado |
| Ctrl + K o clic derecho | Muestra acciones para el elemento |
| Esc | Vuelve del menú o cierra el panel |

Si varias aplicaciones coinciden con `ws`, selecciona WhatsApp y pulsa Enter. Shortcnt aprende de tus elecciones. Para asegurar que siempre quede primero para esa búsqueda, utiliza **Fijar para esta búsqueda**. Los favoritos aparecen también cuando el campo está vacío.

El menú de acciones permite copiar rutas, abrir la ubicación y ejecutar aplicaciones compatibles como administrador. Windows gestiona la elevación de privilegios. Shortcnt funciona con permisos de usuario.

La calculadora admite coma y punto decimal, potencias con `^`, raíces, porcentajes, logaritmos y trigonometría en radianes. El porcentaje funciona como división por cien. Para sumar un 15 % a 200 escribe `200*(1+15%)`.

## Actualizar o desinstalar

**Si vienes de Kuickey**, ciérralo desde la bandeja antes de abrir Shortcnt. El instalador reemplaza la instalación predeterminada y actualiza su entrada de inicio automático. Si usabas la versión portable, extrae el nuevo ZIP y abre `shortcnt.exe`. En el primer inicio, Shortcnt copia la configuración, los favoritos y las fijaciones desde `%LOCALAPPDATA%\Kuickey` y conserva los archivos originales.

- Si usaste el **instalador**, sal de Shortcnt desde la bandeja del sistema. Ejecuta el nuevo instalador para actualizar. Para desinstalar, abre **Configuración → Aplicaciones → Aplicaciones instaladas** en Windows, busca Shortcnt y selecciona **Desinstalar**. Se elimina el inicio automático si corresponde a esa instalación.
- Si usaste el **ZIP portable**, desactiva el inicio automático en Shortcnt y sal desde la bandeja antes de mover o borrar la carpeta extraída.

Ambas versiones comparten los ajustes y favoritos en `%LOCALAPPDATA%\Shortcnt`. Se conservan al actualizar y desinstalar.

## Crear los paquetes desde el código fuente

En Windows, instala Rust mediante rustup, las herramientas de C++ de Visual Studio y el SDK de Windows con `fxc.exe`. Rustup selecciona la versión del compilador indicada en `rust-toolchain.toml`. Para generar el instalador también necesitas [NSIS](https://nsis.sourceforge.io/) 3.10 o posterior. Desde la raíz del repositorio en Developer PowerShell, ejecuta `.\scripts\package.ps1 -Installer` para crear el ZIP y el instalador en `dist`. Si solo quieres el ZIP, omite `-Installer`.

## Datos y solución de problemas

- Shortcnt guarda los ajustes en `%LOCALAPPDATA%\Shortcnt\config.toml` y las preferencias en `preferences.toml`. El índice de archivos se reconstruye en memoria. No se indexa el contenido de los documentos.
- **Borrar preferencias aprendidas** conserva tus favoritos y fijaciones manuales. Para borrar todos los datos, desactiva el inicio automático, sal desde la bandeja y elimina la carpeta local de Shortcnt. Si migraste desde Kuickey, elimina también su carpeta de datos para evitar que vuelva a importarse.
- Si una aplicación nueva no aparece, utiliza **Actualizar índice** en la bandeja. Revisa también los permisos de las carpetas. Los archivos de nube marcados como puntos de reanálisis pueden quedar excluidos.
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

- Comprueba que el logo del panel se adapta al tema de Shortcnt y que el contorno del icono de la bandeja sigue el tema de Windows.
- Alterna entre un cálculo y una búsqueda con muchos resultados. Comprueba que el campo permanece fijo, que puedes desplazarte por la lista y que los clics en el espacio entre las tarjetas llegan a la ventana de atrás.
- Si actualizas desde Kuickey, revisa el atajo, los favoritos, las carpetas y el inicio automático. Comprueba que solo aparece Shortcnt en Inicio después de actualizar la instalación predeterminada.
- Abre una segunda instancia y comprueba que se reutiliza el mismo proceso. Prueba el atajo ocupado por otra aplicación y la recuperación desde la bandeja.
- Alterna entre ventanas y monitores con diferentes escalas. Confirma que puedes escribir inmediatamente, que Esc devuelve el foco y que el panel se oculta al hacer clic fuera.
- Abre programas clásicos y de Microsoft Store. Revisa duplicados, iconos, favoritos, fijaciones y ejecución elevada.
- Crea, renombra y borra un archivo de prueba. Retira su carpeta de los ajustes durante una actualización y verifica que deja de aparecer. Comprueba que escribir rápidamente y pulsar Enter ejecuta la consulta actual.
- Prueba cálculos incompletos, división entre cero y copia al portapapeles. Verifica el idioma, el tema y el arranque después de reiniciar.
- Usa Shortcnt durante una semana con Flow desactivado. Anota las tareas que obliguen a volver a Flow, los fallos de foco y las regresiones de rendimiento.
