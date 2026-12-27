# ytd-mt &nbsp;  &nbsp; <a href="#linux"><img src="docs/os-linux.svg" alt="Linux" width="28" height="28" align="absmiddle"></a>

[English](readme.md) | [中文（简体）](readme.zh-CN.md) | [हिन्दी](readme.hi.md) | [Русский](readme.ru.md) | **Español** | [العربية](readme.ar.md) | [Bahasa Indonesia](readme.id.md)

**Descargador de vídeos de escritorio con una interfaz gráfica configurable y una herramienta de línea de comandos**, basado en [yt-dlp](https://github.com/yt-dlp/yt-dlp) y [ffmpeg](https://ffmpeg.org). Pega un enlace, mira la vista previa, elige lo que quieres y sigue la cola de descargas.

![ytd-gui-mt en el tema ámbar: la cola con el vídeo de una película que se descarga por cuatro conexiones, cada una con su velocidad, encima de su pista de audio ya terminada](docs/queue-mt.png)

> [!NOTE]
> **Este es un fork de [danted4/ytd](https://github.com/danted4/ytd), llamado ytd-mt por el nombre de sus programas (`ytd-mt` y `ytd-gui-mt`).** El programa original está allí. Esta página explica primero qué añade el fork y cómo conseguirlo. Después viene el manual del paquete básico ytd, con las adiciones del fork ya integradas.

## Lo que añade este fork

### Varias conexiones por flujo

En esta compilación (llamada `-mt`), [aria2c](https://github.com/abcfy2/aria2-static-build) descarga cada flujo https por tantas conexiones como permite ajustes → downloads → **connections per download** (de 1 a 16; 4 si no lo cambias; con 1 se usa el descargador propio de yt-dlp; en la CLI, `--connections N`). Cada petición abarca unos 4 MiB. Así, si una conexión se corta o va lenta, solo se retrasa su propia pieza mientras las demás siguen, y una ejecución posterior continúa desde las piezas que ya están. aria2c se instala junto al resto de herramientas la primera vez que se usa. Medido en una red que cortaba cada conexión a los 6 MiB: cuatro conexiones terminaron un archivo de 64 MiB en 9 s, donde el descargador propio de yt-dlp necesitó 147 s. Con una conexión sin cortes no va más rápido. Un recorte no se divide, y en macOS no se divide nada (no hay una compilación de aria2c para macOS).

La fila de la tarea en la cola muestra qué hacen las conexiones:

- un mapa de las piezas del archivo, con las descargadas iluminadas;
- cuántas de las conexiones permitidas están en uso (`4 connections`, o `1 of 4 connections` cuando el servidor dio menos);
- la velocidad de cada conexión;
- cuántas conexiones hubo que reabrir tras un corte (`no reconnects` si ninguna).

La velocidad y el tiempo restante se miden sobre los últimos veinte segundos de toda la tarea, contando los dos flujos de una fusión. ytd detecta cuando una conexión sigue abierta pero no trae nada: tras 30 s sin recibir un solo byte, la descarga vuelve a empezar desde las piezas que ya están.

![La pestaña downloads de la página de ajustes en el tema ámbar: las descargas simultáneas, connections per download con la opción 4 seleccionada y el interruptor de la portada](docs/settings-mt.png)

### Una descarga que sobrevive a una mala conexión

- yt-dlp reconecta un flujo cortado hasta 20 veces, con esperas de 1 a 10 s entre intentos (`reconnecting (3/20): connection reset`). Cuando aun así se rinde, ytd vuelve a ejecutar la descarga desde los archivos parciales (**retrying**, con el motivo y el momento del siguiente intento). La tarea solo falla cuando siete intentos seguidos no traen ni un byte.
- Si se corta la conexión, ytd vuelve a leer la página del vídeo (a los 2, 4 y 8 s) en lugar de fallar de inmediato.
- Un vídeo que llega en fragmentos nunca se guarda con uno de menos.
- **pause** y **stop** funcionan mientras la tarea espera, y la CLI hace lo mismo.

### El idioma de cada pista de audio

Un vídeo puede ofrecer su audio en varios idiomas, y antes no había manera de saber cuál era cuál. Ahora cada flujo de audio termina con su idioma (`130 kbps · m4a · mp4a · German · 8.96 MB`) en las listas de opciones, en las preguntas y en `ytd-mt formats`. La tarjeta dice en qué idiomas viene el audio (`audio: American English (original) · French · German · …`). Si el vídeo está doblado, la pista propia del vídeo va primero. La fila de la cola también muestra el idioma (`MP3 · English`). Al empezar la descarga, ytd pide la pista que elegiste por su idioma, porque yt-dlp vuelve a numerar las pistas de un vídeo así cada vez que lee la página.

```text
$ ytd-mt formats https://www.youtube.com/watch?v=0e3GPea1Tyg
$456,000 Squid Game In Real Life!
audio: American English (original) · Russian · Indonesian · Portuguese · Marathi · Polish · Hindi · Italian · Arabic · Thai · Vietnamese · …
id           type   details
249-drc      audio  49 kbps · webm · opus · American English (original) · stable volume · 9.07 MB
249-0        audio  50 kbps · webm · opus · French · 9.16 MB
249-1        audio  50 kbps · webm · opus · German · 9.17 MB
249-2        audio  50 kbps · webm · opus · Japanese · 9.19 MB
249-3        audio  50 kbps · webm · opus · Simplified Chinese · 9.23 MB
…
```

![La lista de audio de la tarjeta, abierta: seis flujos de la película, cada uno termina con su idioma](docs/audio-mt.png)

### Correcciones menores

- Los nombres de archivo conservan las letras de todos los idiomas.
- Chromium instalado como snap (el de Ubuntu) sirve para iniciar sesión en YouTube.
- El readme explica cómo ejecutar la interfaz gráfica en una distribución de Linux más antigua.

## Una interfaz gráfica que puedes configurar

Todo esto se configura en la página de ajustes (el engranaje de arriba a la derecha) o en la tarjeta de vista previa:

- **appearance:** uno de cinco temas de color (rojo, verde, ámbar, azul, violeta) y, en macOS, con qué intensidad el color del tema tiñe la ventana esmerilada.
- **downloads:** cuántas descargas se ejecutan a la vez (de 1 a 4), **connections per download** (1, 2, 4, 8 o 16) y si los archivos reciben su portada, sus etiquetas y sus capítulos.
- **cada descarga:** la carpeta; MP4, MP3, solo vídeo o un único archivo; la calidad y el idioma de cada flujo; el nombre del archivo; y un recorte.
- **YouTube sign-in:** de qué navegador usar la cuenta cuando YouTube te pide confirmar que no eres un bot, o un archivo cookies.txt.
- **updates:** las versiones de las herramientas y **update tools** (esta compilación no se actualiza sola).

Puedes buscar en la cola y pausar, reanudar, detener, abrir o quitar cada fila. La lista se conserva entre ejecuciones.

![ytd-gui-mt en el tema ámbar: la vista previa de Big Buck Bunny con sus listas de vídeo y audio, cada flujo termina con su idioma, y una cola en la que el vídeo de la película se descarga por cuatro conexiones encima de dos filas terminadas](docs/gui-mt.png)

Las capturas de pantalla usan películas abiertas de Blender Studio (Creative Commons).

## Cómo conseguir este fork

**Linux, x86_64.** La [última versión](https://github.com/PurrSir/ytd-mt/releases/latest) trae los programas compilados:

| Archivo | Qué es |
|---|---|
| `ytd-mt_4.1.12-mt_amd64.deb` | para Debian y Ubuntu: los dos programas y una entrada de menú. `sudo apt install ./ytd-mt_4.1.12-mt_amd64.deb` instala también las bibliotecas que necesita la interfaz gráfica |
| `ytd-mt-4.1.12-mt-linux-x86_64.tar.gz` | para cualquier otra distribución: los mismos dos programas, la entrada de menú e `install.sh`, que los copia por ti en `~/.local` |
| `ytd-mt`, `ytd-gui-mt` | los programas por separado |
| `SHA256SUMS` | las sumas de comprobación de todos ellos |

**Dónde funciona.** Linux en x86_64 con glibc 2.35 o superior (solo la CLI funciona con la 2.34): Ubuntu 22.04 y posteriores, Linux Mint 21 y posteriores, Debian 12 y posteriores, Fedora 36 y posteriores, y las distribuciones rolling release. No funciona en Ubuntu 20.04, Debian 11, RHEL 8 ni nada más antiguo, ni en equipos de 32 bits y ARM, ni en Alpine, macOS o Windows. Se compiló y probó en Ubuntu 24.04, y la CLI también se llegó a ejecutar con la libc de Ubuntu 22.04. Con una glibc anterior a la 2.39, el sistema imprime una línea en cada inicio sobre una versión débil, `GLIBC_2.39`, que no encuentra; no hace ningún daño. La interfaz gráfica necesita OpenGL y unas pocas bibliotecas de X (`libgl1`, `libegl1`, `libx11-6`, `libx11-xcb1`, `libxi6`, `libxcursor1`, `libxrender1`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libwayland-client0`, `libwayland-egl1`), que tiene cualquier escritorio.

Los paquetes contienen solo los dos programas. En la primera ejecución, el propio ytd-mt descarga yt-dlp, ffmpeg, deno y aria2c, cada uno comprobado con las sumas de comprobación de quien lo publica, igual que el original.

**Otro sistema, o una distribución más antigua:** compílalo desde el código fuente (Rust 1.85 o superior; en Linux la interfaz gráfica necesita GTK 3; consulta [Compilar desde el código fuente](#compilar-desde-el-código-fuente)):

```bash
git clone --branch multi-thread https://github.com/PurrSir/ytd-mt.git
cd ytd-mt
cargo build --release --locked --bin ytd-mt
cargo build --release --locked --features gui --bin ytd-gui-mt
```

Los programas quedan en `target/release/ytd-mt` y `target/release/ytd-gui-mt`. Nunca se actualizan solos (una actualización los reemplazaría por el ytd normal). Comparten los ajustes, las cookies y la cola del ytd normal, así que no ejecutes los dos a la vez. A partir de aquí, lee `ytd` como `ytd-mt` y `ytd-gui` como `ytd-gui-mt`.

Las ramas del fork: `multi-thread` es esta compilación; `fixes` es el programa original con sus propios nombres, más lo que se cuenta en [Una descarga que sobrevive a una mala conexión](#una-descarga-que-sobrevive-a-una-mala-conexión) y [Correcciones menores](#correcciones-menores); `main` sigue al original.

## Manual del paquete básico ytd

| Plataforma&nbsp;/&nbsp;sistema | Cómo obtenerlo | Notas |
|---|---|---|
| <img src="docs/os-linux.svg" alt="Linux" width="22" height="22" align="absmiddle">&nbsp;**[Linux](#linux)** | [Última versión](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-unknown-linux-gnu` (interfaz gráfica), `ytd-x86_64-unknown-linux-gnu` (CLI) | x64; la interfaz gráfica necesita GTK&nbsp;3 |
| **[Windows](#windows)** | [Última versión](https://github.com/danted4/ytd/releases/latest): `ytd-gui-x86_64-pc-windows-msvc.exe` (interfaz gráfica), `ytd-x86_64-pc-windows-msvc.exe` (CLI) | Windows 10/11, x64 |
| **[macOS](#macos)** | [Última versión](https://github.com/danted4/ytd/releases/latest): `ytd-gui-<arch>-apple-darwin.app.zip` (interfaz gráfica), `ytd-<arch>-apple-darwin` (CLI); `aarch64` o `x86_64` | Apple silicon e Intel |

**Interfaz gráfica de ytd**

![Interfaz gráfica de ytd en el tema violeta: arriba, el cuadro de enlace vacío con su botón de pegar y la carpeta de descargas; una vista previa del vídeo con las opciones de formato, y una cola con una descarga en curso y una terminada](docs/gui-4.1.12.png)

<table>
   <tr>
   <th>
      cola (tema phosphor)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/queue-4.1.0.png" alt="Cola en el tema phosphor verde, con el cuadro de búsqueda: una descarga en pausa y tres terminadas">
   </td>
   </tr>
   <tr>
   <th>
      ajustes (tema violeta)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/settings-4.1.0.png" alt="La página de ajustes en el tema violeta: pestañas appearance, downloads, YouTube sign-in y updates, con los temas de color y el window tint de macOS">
   </td>
   </tr>
   <tr>
   <th>
      inicio de sesión en YouTube (cuando YouTube pide confirmar que no eres un bot)
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/signin-4.1.0.png" alt="La tarjeta de YouTube sign-in con la lista de los navegadores encontrados en el equipo y una importación de cookies.txt">
   </td>
   </tr>
   <tr>
   <th>
      ytd en la línea de comandos
   </th>
   </tr>
   <tr>
   <td>
      <img src="docs/cli-4.1.0.png" alt="ytd get descargando desde la línea de comandos un clip mp3 de 30 segundos">
   </td>
   </tr>
</table>

Las capturas de pantalla usan películas abiertas de Blender Studio (Creative Commons).

## Requisitos previos

- **No hay nada que instalar.** En la primera ejecución, ytd descarga yt-dlp, ffmpeg y deno (el entorno de ejecución de JavaScript que yt-dlp usa para YouTube) en su propia carpeta. ytd comprueba cada archivo con las sumas de comprobación SHA-256 de quien lo publica.
- **ffmpeg siempre es el de ytd:** ytd instala su propio ffmpeg aunque ya haya uno instalado (en PATH, o instalado con `brew install ffmpeg`), para que todos los equipos fusionen y recorten con la misma compilación. En macOS lo toma de su compilación estática ([danted4/ffmpeg-macos](https://github.com/danted4/ffmpeg-macos), GPL); en Windows y Linux, de la versión `latest` de [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) (antes BtbN/FFmpeg-Builds), que se renueva continuamente. ytd usa un ffmpeg que ya esté en el equipo solo hasta que instala el suyo, o mientras esa instalación falla (por ejemplo, sin conexión), y lo avisa.

## Windows

1. Abre la [última versión](https://github.com/danted4/ytd/releases/latest).
2. Descarga la interfaz gráfica, la CLI o ambas:
   - Interfaz gráfica: `ytd-gui-x86_64-pc-windows-msvc.exe`
   - CLI: `ytd-x86_64-pc-windows-msvc.exe`
3. Haz doble clic en el `.exe` de la interfaz gráfica, o ejecuta la CLI desde PowerShell o el Símbolo del sistema.

> [!IMPORTANT]
> Windows SmartScreen muestra a menudo **Windows protected your PC**, porque las compilaciones no llevan firma de código. El `.exe` no ha fallado; lo ha detenido SmartScreen.
>
> | ⚠️ | Haz esto o la aplicación **nunca se inicia** |
> |---:|:---|
> | 1️⃣ | Haz clic en **More info** |
> | 2️⃣ | Haz clic en **Run anyway** |

Si el Explorador sigue bloqueando el archivo: haz clic con el botón derecho en él → **Properties** → marca la casilla **Unblock** → **OK**, y ejecútalo de nuevo.

## macOS

1. Abre la [última versión](https://github.com/danted4/ytd/releases/latest) y descarga los archivos para tu Mac (Apple silicon `aarch64`, Intel `x86_64`):
   - Interfaz gráfica: `ytd-gui-<arch>-apple-darwin.app.zip`, o el binario suelto `ytd-gui-<arch>-apple-darwin`
   - CLI: `ytd-<arch>-apple-darwin`
2. **Interfaz gráfica:** haz doble clic en el `.app.zip` para descomprimir **`ytd.app`** y arrástralo a **Applications**. Las compilaciones no van firmadas, así que quita la marca de cuarentena que reciben las descargas de GitHub:

   ```bash
   xattr -dr com.apple.quarantine /Applications/ytd.app
   open /Applications/ytd.app
   ```

   Si macOS sigue bloqueándolo («Apple cannot check it for malicious software»): haz clic con el botón derecho en **ytd** → **Open** → **Open**, o ve a **System Settings → Privacy & Security** → **Open Anyway**.

3. **CLI** (o el binario suelto de la interfaz gráfica):

   ```bash
   chmod +x ytd-aarch64-apple-darwin
   xattr -d com.apple.quarantine ytd-aarch64-apple-darwin
   ./ytd-aarch64-apple-darwin
   ```

Con la actualización automática activada, `ytd.app` se actualiza por su cuenta y en el mismo sitio a partir de la versión 4.1.2 (reemplaza su binario, marca la nueva versión y vuelve a firmar la aplicación). Las versiones hasta la 4.1.1 solo anuncian que hay una versión nueva, así que instala la 4.1.2 a mano una vez. Antes, mueve `ytd.app` a Applications: una aplicación que se ejecuta desde Downloads (o desde una carpeta en la que no puedes escribir) solo anuncia las actualizaciones.

## Linux

1. Abre la [última versión](https://github.com/danted4/ytd/releases/latest).
2. Descarga la interfaz gráfica, la CLI o ambas:
   - Interfaz gráfica: `ytd-gui-x86_64-unknown-linux-gnu`
   - CLI: `ytd-x86_64-unknown-linux-gnu`
3. Dales permiso de ejecución:

   ```bash
   chmod +x ytd-gui-x86_64-unknown-linux-gnu ytd-x86_64-unknown-linux-gnu
   ```

4. **Solo la interfaz gráfica:** instala GTK 3 y las bibliotecas xcb. En Debian/Ubuntu:

   ```bash
   sudo apt install libgtk-3-0 libxkbcommon0 libxcb-render0 libxcb-shape0 libxcb-xfixes0
   ```

   La CLI no las necesita.

5. Ejecuta `./ytd-gui-x86_64-unknown-linux-gnu` o `./ytd-x86_64-unknown-linux-gnu`.

### Sumas de comprobación

El archivo `SHA256SUMS` de cada versión lista la suma de comprobación de cada archivo. No necesitas Rust para ejecutar ytd; la compilación desde el código fuente se explica en [Compilar desde el código fuente](#compilar-desde-el-código-fuente).

## Interfaz gráfica

1. Pega un enlace de vídeo y presiona Enter (o haz clic en **fetch**). O haz clic en el botón de portapapeles que está al final del cuadro de enlace vacío: pega el primer enlace que encuentra en lo que copiaste y lo obtiene de inmediato.
2. Revisa la vista previa: miniatura, título, canal, duración y el enlace (haz clic en él para copiarlo). El enlace pasa del cuadro a la vista previa, así que el cuadro queda vacío para el siguiente.
3. Elige qué descargar:
   - **MP4**: vídeo y audio fusionados en un mp4 (recomendado)
   - **MP3**: solo audio, convertido a mp3
   - **VIDEO**: solo vídeo, sin audio
   - **FILE**: un único flujo que ya incluye los dos (a menudo con menos calidad)

   Los archivos reciben la portada del vídeo, el título, el canal, la fecha, el enlace y los capítulos, para que los reproductores de música y vídeo los muestren. La portada solo va en MP4 y MP3 (webm no puede contenerla), y un clip recortado no recibe capítulos. Desactívalo en ajustes → **downloads**.
4. Elige la calidad, cambia el nombre del archivo si quieres y, si lo deseas, fija el inicio y el fin del recorte.

   Cada flujo de audio termina su línea con su idioma (`130 kbps · m4a · mp4a · German · 8.96 MB`), y bajo el título la tarjeta dice en qué idiomas viene el audio del vídeo (`audio: American English (original) · French · German · …`). Si el vídeo está doblado, la pista propia del vídeo aparece primero en la lista de audio y las pistas dobladas van después. Al empezar la descarga, ytd pide la pista que elegiste por su idioma (yt-dlp vuelve a numerar esas pistas cada vez que lee la página). La fila de la tarea en la cola muestra su idioma (`MP3 · English`), y la búsqueda también lo tiene en cuenta. Cuando solo se conoce el idioma propio del vídeo, la tarjeta muestra `language: …` en su lugar.
5. Haz clic en **add to queue**, o en **dismiss** para descartar la vista previa.

Si no escribes un nombre, el archivo recibe el del título del vídeo: se conservan todas las letras y dígitos, sea cual sea el idioma (`Как заваривать чай — 60 секунд` se convierte en `Как-заваривать-чай---60-секунд`), cualquier otro carácter se convierte en `-`, y a continuación van la fecha y la hora. Un título demasiado largo para un nombre de archivo se corta al final de una letra. El nombre que escribas conserva sus espacios y signos de puntuación; solo los caracteres que un nombre de archivo no puede contener en algunos sistemas (`< > : " / \ | ? *`) se convierten en `-`.

En cuanto el cuadro contiene texto, el botón de portapapeles se convierte en una **×**. Ese botón (o Esc) vacía el cuadro y cancela un enlace que se esté cargando o que haya fallado. Una vista previa que ya se está mostrando se queda hasta que la añades a la cola, la descartas u obtienes otro enlace que cargue.

La carpeta que aparece bajo el cuadro de enlace es donde van las descargas. Haz clic en ella para elegir otra. Las descargas que ya están en la cola conservan su carpeta.

Cola:

- Una cola vacía muestra una sola línea en el centro de la ventana.
- Las descargas se ejecutan en paralelo hasta el límite fijado en los ajustes (2 por defecto).
- **Esta es la compilación multi-thread (`-mt`).** aria2c descarga cada flujo por tantas conexiones como permite ajustes → downloads → **connections per download** (4 si no lo cambias; con 1 se usa el descargador propio de yt-dlp). Cada petición abarca unos 4 MiB, así que, si una conexión se corta o va lenta, solo se retrasa su propia pieza mientras las demás siguen. Mientras un flujo está dividido, su fila muestra un mapa del archivo (una columna por cada pocas piezas, con las descargadas iluminadas; el archivo empieza por la izquierda), cuántas de las conexiones permitidas están en uso (`4 connections`, o `1 of 4 connections` cuando el servidor dio menos), la velocidad de cada conexión cuando hay varias, y cuántas conexiones hubo que reabrir tras un corte (`no reconnects` si ninguna). La velocidad y el tiempo restante se miden sobre los últimos veinte segundos de toda la tarea, contando los dos flujos de una fusión, y se etiquetan como estimación (`eta ~1 minute 52 seconds`). Si una conexión sigue abierta sin traer nada, la ejecución vuelve a empezar desde las piezas que ya están tras 30 s sin recibir un byte, igual que tras una conexión cortada. aria2c se instala junto al resto de herramientas la primera vez que se usa. Un recorte no se divide. Esta compilación nunca se actualiza sola y comparte los ajustes, las cookies y la cola del ytd normal, así que no ejecutes los dos a la vez.
- Una descarga nueva muestra **starting** con una barra deslizante mientras yt-dlp lee la página del vídeo, y luego **downloading** con su progreso. Una descarga recortada no tiene tamaño hasta que termina, así que su barra no deja de deslizarse. Si el audio sale más corto que el vídeo (YouTube puede cortar la conexión mientras ffmpeg recodifica un recorte largo), ytd renombra el archivo como `"<name> (short audio)"` y lo descarga una vez más. Si el segundo archivo queda cortado de la misma manera, es que el audio del propio vídeo es más corto: ytd conserva el segundo archivo y elimina el marcado. En caso contrario, la tarea falla con ese motivo y conserva el archivo más largo con el nombre marcado; al reintentar la tarea, se descarga otra vez. **merging** y **converting** se muestran mientras ffmpeg termina el archivo, y después **embedding** mientras se incrustan la portada y las etiquetas. Si la portada no se puede añadir, el archivo se guarda sin ella y su fila dice **saved without cover**; si las etiquetas no se pueden añadir, el archivo se guarda sin nada de eso (**saved without cover, tags or chapters**).
- **pause** conserva el archivo parcial y **resume** continúa desde él. **stop** cancela la descarga y elimina los archivos parciales.
- **Reintentos cuando la conexión se corta una y otra vez.** Cuando se corta la conexión, yt-dlp se reconecta solo: 20 intentos, con esperas de 1 a 10 s entre ellos, y la fila dice **reconnecting (3/20): connection reset**. Si aun así se rinde, la tarea muestra **retrying** con el motivo y el momento del siguiente intento (5 s, luego 10, 20, 40, 60 y 60), y yt-dlp vuelve a ejecutarse desde los archivos parciales. Un intento que trae más bytes hace que esas esperas empiecen de cero, así que una descarga por una conexión que se corta cada pocos minutos acaba terminando. La tarea solo falla cuando siete intentos seguidos no traen nada. Entonces muestra el motivo y cuánto tiempo estuvo intentándolo. **pause** y **stop** funcionan mientras la tarea espera. Un fallo del propio vídeo (privado, eliminado, formato inexistente) no se vuelve a intentar. Cuando se corta la conexión mientras ytd lee la página de un enlace, ytd lo vuelve a intentar de la misma manera (a los 2, 4 y 8 s).

Un vídeo que llega en fragmentos (HLS, DASH) nunca se guarda con un fragmento de menos. Cuando un fragmento no se deja descargar, la tarea falla y vuelve a empezar desde ese fragmento, en lugar de que yt-dlp lo salte y termine el archivo sin él.
- **search** filtra la lista por título, enlace, carpeta, tipo, fecha o estado. Esc limpia la búsqueda.
- Haz clic en un título para abrir su carpeta. La lista se guarda entre ejecuciones.

Barra superior:

- El título es **ytd**, seguido de la versión y **by danted4**. **ytd** te lleva de vuelta a las descargas, la versión abre la página de su lanzamiento en GitHub y **danted4** abre el perfil de GitHub del autor.
- Una marca de verificación significa que las herramientas están listas.
- **auto-update** (desactivado por defecto) mantiene ytd y sus herramientas al día desde GitHub Releases. Una versión nueva se descarga con una notificación emergente que muestra el progreso. Después, un aviso ofrece **restart now** (las descargas en curso se pausan y vuelven en pausa; en macOS la aplicación se reinicia en el mismo sitio y conserva su icono en el Dock) o **later** (la versión nueva se ejecuta a partir del siguiente inicio).
- El engranaje abre la página de ajustes. Ajustes tiene cuatro pestañas:
  - **appearance**: el tema de color y, en macOS, el **window tint** (con qué intensidad el color del tema tiñe la ventana esmerilada; fijado al 100% en pantalla completa)
  - **downloads**: las descargas simultáneas y **add cover, tags and chapters** (activado por defecto)
  - **YouTube sign-in**: ver más abajo
  - **updates**: la actualización automática, las versiones de las herramientas, **update tools** y **open tools folder**. Cuando presionas **update tools**, el programa consulta GitHub y descarga solo las herramientas que falten (un ffprobe que falta cuenta) o que estén por detrás de su última versión; si no hay ninguna, dice que están al día. En Windows y Linux, ffmpeg cuenta como desactualizado cuando su compilación tiene 30 días, porque quien lo publica saca una nueva cada día. Para reparar una herramienta dañada, bórrala en **open tools folder** y presiona **update tools**, o ejecuta `ytd tools update --force`.
- Una barra fina en la parte inferior enlaza a **GitHub** (la página de issues, para informar de un problema) y al servidor de **Discord** de ytd (una invitación a la que cualquiera puede unirse para hablar del programa). Las notificaciones emergentes aparecen justo encima.

En macOS la ventana es de cristal esmerilado, como en torrenter. En Windows y Linux sigue siendo opaca.

### «Sign in to confirm you're not a bot»

A veces YouTube le pide a un equipo que demuestre que no es un bot, sobre todo después de muchas descargas. Entonces ytd muestra **YouTube wants a signed-in browser**, con la lista de los navegadores instalados en tu equipo:

- Elige el navegador en el que usas YouTube. ytd lee las cookies de YouTube de ese navegador desde su perfil en el disco (no se abre ninguna ventana del navegador) y las envía solo a YouTube: los enlaces a otros sitios nunca las reciben.
- ytd prueba cada opción antes de guardarla. Si una opción falla, ytd dice por qué y qué hacer a continuación (por ejemplo: que cierres el navegador, o que ese navegador cifra sus cookies).
- **import cookies.txt…** funciona con cualquier navegador: exporta las cookies de youtube.com en formato Netscape (cookies.txt) con una extensión del navegador para archivos cookies.txt y elige el archivo.
- Cámbialo, o deja de usarlo, en ajustes → **YouTube sign-in**.

Navegadores compatibles: Firefox, Chrome, Edge, Brave, Opera, Vivaldi, Chromium, Safari y Whale. Lo que pide cada sistema operativo:

- **macOS:** Chrome, Edge, Brave y los demás navegadores basados en Chromium guardan en el llavero la clave de sus cookies, así que macOS te pide la contraseña de inicio de sesión la primera vez que ytd las lee. Elige **Always Allow**. Con **Allow** te la vuelve a pedir por cada vídeo, porque cada obtención y cada descarga vuelve a leer las cookies. Las cookies de Safari necesitan que ytd tenga el permiso Full Disk Access (System Settings → Privacy & Security). Firefox no pide nada.
- **Windows:** Chrome y los demás navegadores basados en Chromium bloquean su archivo de cookies mientras están abiertos (algunos siguen ejecutándose en la bandeja del sistema después de cerrar la ventana), y las versiones recientes cifran sus cookies de modo que solo el propio navegador puede leerlas. Cerrar el navegador resuelve el bloqueo, pero no el cifrado. Funcionan Firefox o un archivo cookies.txt.
- **Linux:** los navegadores basados en Chromium guardan la clave en el llavero del escritorio (GNOME Keyring o KWallet), que puede pedir que lo desbloquees. Chromium instalado como snap (el de Ubuntu) guarda sus perfiles en `~/snap`, y ytd indica a yt-dlp dónde están.

Una exportación cookies.txt deja de funcionar en cuanto el navegador que la hizo renueva las cookies de la sesión, y con YouTube esto ocurre a menudo. Para conseguir una que dure, expórtala desde una sesión que no use nada más: abre una ventana privada, inicia sesión en YouTube, ve a `youtube.com/robots.txt`, exporta las cookies y luego cierra la ventana privada sin cerrar sesión.

## Línea de comandos

```text
ytd                      preguntas interactivas (URL, tipo, calidad, nombre, recorte)
ytd get <url> [options]  descargar sin preguntas
ytd formats <url>        listar los formatos que ofrece un vídeo, cada uno con su idioma
ytd tools [status|install|update [--force]]
ytd cookies [status|browser <name>|file <path>|off]
```

`ytd tools update` descarga solo las herramientas que estén por detrás de su última versión; `--force` vuelve a instalarlas todas.

Cada comando instala primero cualquier herramienta que le falte a ytd, incluido el ffmpeg propio de ytd. Mientras esa instalación no pueda hacerse (sin conexión, o con GitHub bloqueado), cada comando la vuelve a intentar y espera a que la conexión agote el tiempo de espera. Solo entonces continúa con un aviso, usando un ffmpeg que ya esté instalado.

`ytd cookies browser firefox` (o `file cookies.txt`) comprueba el inicio de sesión en YouTube del navegador y, si funciona, lo usa a partir de entonces. Para una sola ejecución, añade `--cookies-from <browser>` o `--cookies <file>` a cualquier comando.

Opciones de `ytd get`:

| Opción | Significado |
|---|---|
| `--kind merged\|audio\|video\|single` | qué descargar (por defecto `merged`) |
| `--video <id\|1080p\|best>` | flujo de vídeo (por defecto: el mejor) |
| `--audio <id\|best>` | flujo de audio (por defecto: el mejor; en un vídeo doblado, su pista propia) |
| `--name <file>` | nombre de salida, extensión opcional; si no se indica, el archivo recibe el nombre del título del vídeo, igual que en la interfaz gráfica |
| `--start <t>` `--end <t>` | recorte, por ejemplo `3`, `3:00` o `1:02:03` |
| `--dir <folder>` | dónde guardar |
| `--connections <N>` | conexiones por flujo para esta ejecución (1: el descargador propio de yt-dlp; por defecto, el valor del ajuste) |
| `--no-embed` | sin portada, etiquetas ni capítulos para esta ejecución (por defecto se aplica el ajuste **add cover, tags and chapters** de la interfaz gráfica; funciona con todos los comandos) |

Ejemplo: `ytd get https://www.youtube.com/watch?v=jNQXAC9IVRw --kind audio --start 3 --end 0:10`

Ctrl-C cancela una descarga y elimina sus archivos parciales.

Con una conexión que se corta una y otra vez, ytd vuelve a ejecutar la descarga desde sus archivos parciales, igual que en la interfaz gráfica (consulta más arriba **Reintentos cuando la conexión se corta una y otra vez**), y vuelve a leer la página del vídeo a los 2, 4 y 8 s.

## Dónde se guarda cada cosa

- **Descargas:** `Downloads/ytd`, o `Downloads/ytd-downloads` cuando ya hay ahí un archivo llamado `ytd` (por ejemplo, la CLI). Cámbiala con la carpeta que está bajo el cuadro de enlace o con `--dir` en la CLI.
- **Descargas sin terminar:** cada una guarda sus archivos parciales en su propia carpeta dentro de `.ytd-parts`, en la carpeta de descargas. Si detienes o quitas una descarga, solo se elimina esa carpeta; los archivos terminados nunca se tocan.
- **Ajustes, lista de tareas y herramientas:**
  - Windows: `%APPDATA%\ytd`
  - macOS: `~/Library/Application Support/ytd`
  - Linux: `~/.config/ytd`

## Compilar desde el código fuente

Necesita Rust 1.85 o superior.

```bash
cargo run                                  # CLI (ytd-mt en esta rama)
cargo run --features gui --bin ytd-gui-mt  # interfaz gráfica
cargo test --all-features
```

En Linux la interfaz gráfica necesita `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`.

Los archivos de la versión para Linux se compilan en una Ubuntu reciente y necesitan una glibc reciente: la interfaz gráfica necesita la 2.43 o superior, así que en una distribución más antigua, como Ubuntu 24.04 (glibc 2.39), no arranca (`version 'GLIBC_2.43' not found`). Ahí, compílala desde el código fuente; así se enlaza con la glibc del propio equipo.

## Uso responsable

ytd es una herramienta de propósito general basada en yt-dlp. Descarga solo lo que tengas derecho a descargar: tus propias subidas, vídeos bajo una licencia que lo permita (como Creative Commons) o contenido que el titular de los derechos te permita guardar.

- Guardar un vídeo para verlo sin conexión en el ámbito personal también puede ir contra los términos de un sitio. Los términos de YouTube, por ejemplo, solo permiten descargas donde YouTube ofrece un botón o un enlace de descarga. La ley de derechos de autor también varía de un país a otro, así que comprueba qué se aplica donde vives.
- No uses ytd para redistribuir, volver a subir o vender contenido de otras personas, ni para saltarte los muros de pago. No descifra contenido multimedia protegido con DRM.
- El inicio de sesión en YouTube envía las cookies de YouTube de tu propio navegador, así que las descargas se hacen con tu cuenta y los términos de YouTube se aplican a esa cuenta.

ytd no está afiliado a YouTube, Google, yt-dlp, FFmpeg ni Deno. Se ofrece tal cual, sin garantía, y sus autores no se hacen responsables del uso que se le dé; consulta la [licencia](LICENSE).

## Licencia

[ISC](LICENSE)
