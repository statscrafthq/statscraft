<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.svg">
    <img alt="Statscraft" src="docs/images/banner-light.svg" width="720">
  </picture>
</p>

[English](README.md) · Español · [简体中文](README.zh-CN.md)

Esta traducción sigue el README.md en inglés de la versión 0.54.0. Si los dos textos no coinciden, vale el inglés.

Statscraft es un programa gratuito de estadística para las ciencias sociales con código fuente disponible, pensado desde la primera línea para trabajar con agentes de IA. Es una alternativa a PSPP, Stata y SAS: lee archivos .sav y ejecuta la sintaxis que ya tiene, en Windows, macOS y Linux. Dos programas escritos en Rust comparten un mismo motor: la línea de comandos `statscraft` y la ventana de escritorio `statscraft-gui`.

[Descargar](https://statscraft.org/download.html) · [Documentación](https://docs.statscraft.org) · [Sitio web](https://statscraft.org)

![La ventana de resultados de Statscraft: una tabla personalizada de satisfacción y canales por región, con letras de significación](docs/images/output-window.png)

## Instalación

Descargue el paquete para su sistema en la [página de descargas](https://statscraft.org/download.html); cada uno trae la ventana y la línea de comandos.

- **Windows:** ejecute el `setup.exe`. Se instala para su usuario y no pide derechos de administrador. También hay un `.zip` sin instalador.
- **macOS:** descomprima el `.tar.gz` y arrastre `Statscraft.app` a Aplicaciones. La primera vez, permítalo en Ajustes del Sistema > Privacidad y seguridad.
- **Debian y Ubuntu:** `sudo apt install ./statscraft_X_amd64.deb`
- **Otros Linux:** descomprima el `.tar.gz` en `~/.local` ([los pasos](docs/install.md#other-linux), en inglés).

En Linux los programas necesitan glibc 2.39 o posterior: Ubuntu 24.04, Debian 13 o Fedora 40, o una versión más reciente. En un sistema más antiguo, [compílelo desde el código fuente](CONTRIBUTING.md#build-from-source).

Después abra **Statscraft** desde el menú de aplicaciones, o compruebe la línea de comandos con `statscraft --version`. Para probarlo con datos inventados, use el archivo de ejemplo de [docs/sample](docs/sample/README.md) y siga [Primeros pasos](docs/getting-started.md) (en inglés). [Instalar y actualizar](docs/install.md) (en inglés) tiene todos los pasos, la desinstalación y las actualizaciones.

## Por qué usarlo con un agente de IA

- **Todo es sintaxis.** Un agente escribe comandos que usted puede leer, guardar, volver a ejecutar y compartir, no clics que nadie puede repetir.
- **Resultados que un agente puede leer.** Cada resultado vuelve como JSON con los números sin redondear, y un error indica su línea y su columna, a menudo con una pista.
- **Pasos pequeños.** Una sesión conserva los datos entre ejecuciones, así que un agente trabaja por partes. Una comprobación se ejecuta sobre una copia y no escribe nada, y una ejecución fallida deja los datos de la sesión como estaban (los archivos que ya escribieron o borraron los comandos anteriores de esa ejecución quedan cambiados).
- **Usted mira y decide.** El trabajo del agente se ve en la ventana mientras ocurre, y Deshacer da un paso atrás.

Ejecute `statscraft connect` una vez para añadir Statscraft a los agentes de IA de su equipo. [Statscraft para agentes de IA](docs/ai-agents.md) (en inglés) explica cómo debe trabajar un agente, y [Conecte su agente de IA](docs/connect.md) (en inglés) explica qué cambia el comando.

## Qué hace

- **Archivos de datos.** Lee y escribe archivos .sav y .zsav con sus etiquetas, valores perdidos y conjuntos de respuestas múltiples. Abre libros de Excel y archivos de texto, y escribe archivos de Excel, CSV y Stata.
- **Preparación de datos.** Calcular, recodificar, seleccionar, ponderar, agregar, fusionar y reestructurar, con macros y el lenguaje matricial.
- **Tablas personalizadas.** Recuentos, porcentajes y medias por grupos, con totales, subtotales, conjuntos de respuestas múltiples y pruebas de significación marcadas con letras.
- **Estadística.** Frecuencias, tablas cruzadas, medias, pruebas t y análisis de varianza; regresión lineal, logística y muchas otras; modelos lineales generales, generalizados y mixtos; análisis factorial, de conglomerados y de árboles; análisis de supervivencia, previsión, muestras complejas, pruebas bayesianas y análisis de potencia.
- **Resultados.** Tablas y gráficos a Excel, Word, PowerPoint, PDF y páginas web. Los gráficos llegan a los programas de oficina como gráficos que se pueden editar.
- **Agentes de IA.** Un servidor MCP, salida en JSON, sesiones que conservan los datos entre ejecuciones y errores con línea y columna, para que un agente haga el análisis mientras usted lo sigue en la ventana.

Las [páginas de comandos](docs/commands/README.md) (en inglés) describen cada comando.

Statscraft es un proyecto independiente. No está afiliado ni respaldado por los fabricantes de otros programas de estadística ni por la suite ArtCraft. Los nombres de productos son marcas de sus propietarios.

Estado: en desarrollo temprano. La [licencia MITNC-1.0](LICENSE) concede permisos similares a los de la licencia MIT, pero excluye a Anthropic y a las demás partes indicadas en la sección 2.

## Documentación

La documentación está en [docs.statscraft.org](https://docs.statscraft.org) y las mismas páginas están en `docs/`. Por ahora está en inglés.

- [Primeros pasos](docs/getting-started.md): de la instalación a una tabla personalizada en Excel, con un archivo de ejemplo.
- [Instalar y actualizar](docs/install.md): cada paquete, la desinstalación y las actualizaciones.
- [La ventana](docs/window.md): el editor de datos, el editor de sintaxis, los resultados, los menús y las tablas personalizadas.
- [La línea de comandos](docs/command-line.md): cada subcomando y opción, las sesiones, la salida en JSON, los códigos de salida, la exportación a Excel y la sesión en vivo de la ventana.
- [Bases de datos](docs/databases.md): guardar conjuntos de datos en SQLite, PostgreSQL, MySQL, MariaDB o Dolt, y recodificarlos allí.
- [Agentes de IA](docs/ai-agents.md): cómo debe trabajar un agente con Statscraft e instrucciones para pegar en el suyo.
- [Conectar su agente de IA](docs/connect.md): añadir Statscraft a los agentes de IA de su ordenador.
- [El servidor MCP](docs/mcp.md): las herramientas que recibe una aplicación de agentes, las sesiones y la seguridad.
- [Complementos](docs/plugins.md): programas que colorean y comentan las celdas de las tablas personalizadas.
- [Comandos](docs/commands/README.md): una página por comando.
- [Registro de cambios](CHANGELOG.md): qué trae cada versión.

## Contribuir

[CONTRIBUTING.md](CONTRIBUTING.md) explica cómo compilar desde el código fuente, ejecutar las pruebas y publicar una versión. Las [notas para desarrolladores](docs/developers/README.md) y [Escribir un complemento](docs/developers/plugins.md) contienen los detalles que hay detrás de las guías de usuario.
