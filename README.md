# PC Toolkit

<img src="assets/pc-toolkit.png" width="72" align="right" alt="">

Mi librería de pequeñas utilidades para Windows, con **un solo instalador** y un
**gestor en la bandeja del sistema** (al estilo de PowerToys) para activarlas,
configurarlas, instalarlas o quitarlas.

Funciona en Windows 10/11, **sin permisos de administrador** y sin instalar nada
aparte de PowerShell, que ya viene con Windows. Las herramientas que integran programas de
otros (**Everything**, **LocalSend**, **rustyfiles**, **Arke**, **Filee**, **Jarvis**, **Partidas** y el **Monitor**) los instalan solas si faltan; de todas
ellas, solo Everything (para su servicio de indexado) y el Monitor (para la temperatura de la CPU y los FPS)
piden permisos de administrador, una vez.

## Herramientas

| Herramienta | Qué hace |
|---|---|
| **Audio AutoSwitch** | Cambia la salida de audio al conectar un dispositivo (auriculares Bluetooth, USB...) y vuelve al anterior disponible al desconectarlo. Cambio rápido desde el panel o con **Ctrl + Alt + A**. |
| **Jarvis** | Asistente de voz con [OpenJarvis](https://github.com/open-jarvis/OpenJarvis): pulsa **Ctrl + Alt + J**, habla y te responde en voz alta en castellano, con una voz local gratuita o una de [ElevenLabs](https://elevenlabs.io). Entiende y piensa en tu PC (Whisper + Ollama). |
| **Barra de tareas** | Configura posición, ocultación automática, alineación y tamaño de los iconos, búsqueda y pantallas de la barra de tareas, con un perfil independiente para Escritorio remoto. Botón y atajo (**Ctrl + Alt + B**) para restablecerla cuando la ocultación automática deja de responder. |
| **Exploradores: rustyfiles y Arke** | Sustituyen al Explorador de Windows por uno mucho más rápido: [rustyfiles](https://github.com/gelenmedya/rustyfiles) o [Arke](https://github.com/Koimsurai/Arke), hechos en Rust, que nunca se quedan esperando al disco. Activar uno hace que las carpetas y **Win + E** se abran en él; solo puede haber uno activo, y al desactivarlo todo vuelve al Explorador. |
| **Filee** | Convierte archivos a otro formato sin salir del Explorador y sin subirlos a ningún sitio, con [Filee](https://github.com/KnifeLemon/Filee) (más de 250 formatos): **Ctrl + arrastrar** y eliges el formato en el círculo que sale junto al ratón, o clic derecho › Convertir con Filee. Carpetas vigiladas y comando `filee` para la terminal. |
| **Everything** | Con **Ctrl + Alt + F** abre una ventana para buscar cualquier archivo o carpeta del PC por su nombre al instante, con el índice de [Everything](https://www.voidtools.com) (voidtools). Abre el resultado, su carpeta o copia su ruta sin tocar el ratón. |
| **Juegos** | Al abrir cada juego de la lista, desactiva el HDR de su pantalla mientras está abierto (los juegos sin HDR se ven lavados con él) y lo pone en ventana sin bordes ocupando justo la pantalla elegida: se ve como en pantalla completa, pero no se minimiza al pasar a otra pantalla. |
| **Modo juegos** | Los emuladores (KytyPS5...) van mucho más lentos con el hipervisor de Windows (Hyper-V/VBS), que WSL2 y Docker necesitan. Crea una entrada de arranque sin hipervisor ni VBS: se cambia de modo desde su tarjeta o desde el aviso que sale al abrir un emulador (y al abrir Docker o WSL en modo juegos, ofrece volver). El modo se mantiene en cada reinicio hasta que lo cambies. Pide administrador una sola vez, al instalarla. |
| **Monitor** | Una ventanita siempre encima, donde la pongas, con lo que elijas: FPS, tiempo por fotograma y 1 % más lentos; uso, temperatura, frecuencia y consumo de CPU y GPU; VRAM, memoria, disco, red, ventiladores, batería y hora. Perfiles (Juegos, Trabajo, Completo o los tuyos) con sus datos, su aspecto, su sitio y su atajo. **Ctrl + Alt + O** la muestra u oculta. |
| **La Estantería** | Lector de cómics, manga y libros (cbz, cbr, cb7, pdf, djvu, epub, mobi, fb2…) de tus carpetas, de catálogos y de bibliotecas ([tu Archivador](https://github.com/ikerlorente11/estanteria), OPDS, Komga, Kavita, WebDAV, Suwayomi), con el progreso, notas y marcadores sincronizados con la web y el móvil. **Ctrl + Alt + L** la abre; los cómics y libros del Explorador se abren con ella. |
| **El Puntero** | Usa el móvil como ratón y teclado del PC por la wifi, con la [app de Android](https://github.com/ikerlorente11/puntero): touchpad con gestos, botones de ratón, modo aire (mueves el puntero girando el móvil), teclado en directo con dictado, multimedia y volumen, presentaciones, ventanas y apps, webs y apagar o bloquear el PC. Se empareja con un QR y va cifrado. |
| **El Reproductor** | Reproductor de música: la de tus carpetas, con letras sincronizadas, listas y las teclas multimedia, y cualquier canción, disco o artista del catálogo sin descargarlo (suena desde YouTube Music). Con su motor de descargas (se instala desde la app) busca artistas, discos y canciones aunque no los tengas y los baja a tu PC; sigue a tus artistas y lo nuevo llega solo. Conectado a [tu Archivador](https://github.com/ikerlorente11/reproductor), toda la música de tu nube, sin conexión, historial y «seguir escuchando» entre dispositivos. También Navidrome/Subsonic y Jellyfin. Mini reproductor siempre encima (una tarjeta o una barra, donde la pongas), lo que más escuchas en el inicio y la información de cada canción. Todas las canciones igual de fuertes y sin silencios, ecualizador de 10 bandas, volumen extra y elegir la salida; temporizador para dormir, radio al acabar la cola y seguir sonando en la bandeja al cerrar. **Ctrl + Alt + M** lo abre. |
| **El Archivador** | App de escritorio de tu nube ([El Archivador](https://github.com/ikerlorente11/el_archivador)), como la de MEGA: sube y baja archivos y carpetas rápido (arrastrándolos a la ventana o con **Enviar a › El Archivador**), con una cola que se pausa y reanuda lo que se cortó, y mantiene sincronizadas entre tus PC y la nube las carpetas que elijas (en los dos sentidos, solo subir o solo bajar). En casa va por la red local. Enlaces públicos con contraseña. Un clic en su icono de la bandeja abre un panel con cómo va todo, lo último que se ha subido y bajado y el almacenamiento. |
| **Keyboard Sound** | Reproduce un sonido al pulsar cada tecla. Varios sonidos, volumen propio (sin tocar el del sistema), campo de prueba y opción de iniciar con Windows. |
| **LocalSend** | Pasa archivos entre el PC, el móvil y otros ordenadores de la red local, sin cuenta ni Internet, con [LocalSend](https://localsend.org). Lo deja en la bandeja para recibir y lo añade al menú **Enviar a** del Explorador. |
| **Partidas** | Guarda solo las partidas de tus juegos, con historial: las de Steam, Epic, Ubisoft, GOG, EA y Xbox y las de tus emuladores (PS1 a PS5, PSP, Vita, Switch, GameCube, Wii, 3DS, RetroArch...). En su app, los juegos por plataforma con sus carátulas y, en cada uno, su línea de tiempo: vuelve a cualquier punto, ponle nombre y etiquetas (Terminado, 100 %...) y crea ramas para probar otro camino sin perder el que llevas. |
| **Sonidos de dispositivos** | Cambia los sonidos de Windows al conectar y desconectar un dispositivo (USB...) por otros de una biblioteca: espada, Discord, Windows XP, globo, memes... Al desactivarla vuelven los de Windows. |
| **Traductor** | Con **Ctrl + Alt + T** abre una ventana para traducir palabras o textos entre más de 35 idiomas, con detección automática del idioma, traducción mientras escribes y copia con una tecla. |

## Instalar en un PC nuevo

**[⬇ Descargar PCToolkit-Setup.exe](https://github.com/ikerlorente11/pc-toolkit/releases/latest/download/PCToolkit-Setup.exe)**,
ábrelo, marca las herramientas que quieras y pulsa **Instalar**. El instalador
descarga siempre la última versión, así que el `.exe` sirve aunque sea antiguo.

> Como el `.exe` no está firmado, Windows puede mostrar *"Windows protegió su PC"*:
> pulsa **Más información → Ejecutar de todas formas**.

No hay que configurar nada al instalar: todo se ajusta después desde el gestor.

Sin descargar nada, desde **PowerShell** (normal, sin admin):

```powershell
irm https://raw.githubusercontent.com/ikerlorente11/pc-toolkit/main/install.ps1 | iex
```

Desde el repo clonado también puedes hacerlo sin preguntas:

```powershell
git clone https://github.com/ikerlorente11/pc-toolkit.git
cd pc-toolkit
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Tools all            # todas
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Tools taskbar-rdp    # solo algunas
```

Si en ese PC ya tenías instaladas las versiones sueltas antiguas
(`audio-autoswitch`, `taskbar-rdp`), el instalador las migra solo y conserva la
configuración de los auriculares.

## El gestor

Pulsa el icono de PC Toolkit en la bandeja del sistema: se abre un panel abajo a
la derecha, como el de PowerToys (redondeado, con fondo de cristal en Windows 11 y
el tema y color de acento de tu Windows). También está en el menú Inicio y, por
defecto, arranca con Windows. No se cierra al pulsar fuera: se cierra con su botón
**×**, con **Esc** o con el mismo icono (sigue en la bandeja). Mientras está abierto
sale en la barra de tareas como cualquier ventana; si queda detrás de otras, el
icono de la bandeja lo trae delante.

- **Instaladas**: interruptor para activarlas o desactivarlas sin desinstalarlas;
  pulsa una para entrar en sus ajustes, ver su registro o desinstalarla.
- **Disponibles**: botón **Instalar**. Todo se hace en segundo plano con una barra
  de progreso, sin congelar el panel.
- **Vista** (botón junto a la rueda dentada): alterna entre lista (con descripción y el
  cambio rápido de audio) y cuadrícula (mosaicos compactos de 2 en 2).
- **Grupos plegables**: pulsa "Instaladas" o "Disponibles" para plegarlos o desplegarlos.
  La vista y los grupos plegados se recuerdan.
- **Orden**: en Ajustes → Portada → Orden de las herramientas se cambia con flechas; por
  defecto es alfabético por nombre.
- **Ajustes** (rueda dentada): iniciar con Windows, aplicaciones de arranque (ver abajo),
  actualizaciones (ver abajo), abrir la carpeta y salir.

### Aplicaciones de arranque

En **Ajustes → Aplicaciones de arranque** se elige qué se abre solo al iniciar sesión:

- **PC Toolkit**: el gestor y cada herramienta instalada que tenga algo que arrancar (las que se quedan
  vigilando, como Audio AutoSwitch o el Monitor, y las apps, como El Puntero, El Reproductor o La Estantería).
  Quitar una no la desactiva: sigue funcionando si la abres tú. Lo elegido se mantiene al actualizar.
- **Otras aplicaciones**: todo lo demás que arranca con Windows (registro, carpeta Inicio y apps de la
  Tienda), con un interruptor como en el Administrador de tareas. No se borra nada: se marca como
  deshabilitado igual que lo hace Windows, así que también se ve en el Administrador de tareas. Las de
  «todos los usuarios» piden permisos de administrador al cambiarlas.

### Actualizaciones

PC Toolkit y los programas que instalan algunas herramientas (**La Estantería**, **El Puntero**, **El Reproductor**,
**El Archivador**, **LocalSend** y **Everything**) se actualizan cada uno por su lado, sin reinstalar nada (rustyfiles, Arke y Filee
se actualizan solos, sin pasar por PC Toolkit):

- El gestor busca versiones nuevas en segundo plano, sin congelar el panel: un minuto y medio después de
  arrancar y luego cada 6 horas. **Ajustes → Actualizaciones → Buscar actualizaciones** revisa en ese momento
  PC Toolkit y todas las apps, y lista lo que tiene versión nueva, cada una con su botón **Actualizar** (y
  **Actualizar todo** si hay varias), o dice que todo está al día.
- La página de cada herramienta con app tiene su sección **Actualizaciones**: versión instalada y última,
  botón **Actualizar** (con su progreso y su registro, como instalar) y el interruptor **Actualizar
  automáticamente**. PC Toolkit tiene el suyo en Ajustes. Por defecto están apagados.
- Con el interruptor activado, la versión nueva se instala sola y sale un aviso al terminar
  («La Estantería 0.5.1 · Actualización instalada»). Si la app está abierta **no se cierra**: se vuelve a
  intentar cada 30 minutos hasta que la cierres. PC Toolkit se actualiza solo con el panel cerrado y vuelve a
  la bandeja; al arrancar la versión nueva lo avisa.
- Con el interruptor apagado, se avisa: «Actualización disponible» en su tarjeta de la portada y en su página,
  un aviso arriba en la portada para PC Toolkit y el texto del icono de la bandeja.
- El botón **Actualizar** sí cierra la app si está abierta (lo has pedido tú) y la vuelve a abrir si hacía falta
  (LocalSend, Everything).
- Everything se instala para todo el equipo y actualizarlo pide **permisos de administrador**, así que nunca se
  actualiza solo: solo avisa, y al pulsar Actualizar Windows pregunta.
- Lo último que se encontró se guarda en `data\updates.json` (así no se pregunta a GitHub en cada repintado: son
  dos consultas a su API por revisión) y los interruptores en `data\manager.json`. Jarvis no entra: su entorno de
  Python y OpenJarvis se rehacen al reinstalarlo, y Ollama se actualiza solo.

### Audio AutoSwitch

- **Cambio rápido**: en la portada del panel, debajo de Audio AutoSwitch, sale el
  dispositivo que suena; púlsalo y elige en la lista desplegable entre tus dispositivos
  habilitados que estén conectados.
- **Ctrl + Alt + A**: pasa al siguiente dispositivo habilitado conectado y muestra un aviso
  abajo en el centro (como el de volumen). Funciona mientras PC Toolkit esté en la bandeja.
  Se cambia (o se desactiva) en la página de la herramienta → Atajo de teclado.

En su página de ajustes:

- **Sonando ahora**: cambia a mano entre los dispositivos conectados sin apagar nada.
- **Dispositivos habilitados**: los que se ponen solos al encenderse y los únicos que
  salen en el cambio rápido y en el atajo. Por
  defecto, los Bluetooth, los USB y los auriculares; no los monitores HDMI ni los
  altavoces internos (si Windows cambia solo a un monitor que despierta, se vuelve
  a lo que sonaba).
- **Dispositivo por defecto**: al que volver cuando ya no queda nada encendido, o
  ninguno para que decida Windows.
- **Usar también su micrófono**: el micro sigue al dispositivo de salida.

### Barra de tareas

- **Perfil normal** y **perfil de Escritorio remoto** (opcional; si está desactivado se aplica
  el normal). Cada perfil define: posición (abajo o arriba; también a los lados en
  Windows 10), ocultación automática, alineación y tamaño de los iconos, búsqueda (oculta,
  icono o cuadro) y si la barra aparece en todas las pantallas. Se aplican al iniciar sesión,
  al conectarse por Escritorio remoto y al volver a la sesión local.
- **Refrescar** (botón en la portada y en su página, o **Ctrl + Alt + B**): restablece la
  barra cuando la ocultación automática deja de responder.

> Cambiar la posición reinicia el Explorador de Windows. Windows 11 no admite la barra en
> los laterales (queda vacía), por eso ahí solo se ofrece abajo y arriba.

### Everything

- **Ctrl + Alt + F** (o el botón **Buscar** de la portada) abre una ventana arriba, centrada; busca
  **mientras escribes** en el índice de Everything, que responde en milisegundos aunque haya millones de
  archivos. Vale su sintaxis: `*.pdf`, `ext:mp4 vacaciones`, `size:>1gb`...
- **Intro** abre el resultado, **Ctrl + Intro** abre su carpeta con él seleccionado,
  **Ctrl + Mayús + Intro** lo abre como administrador y **Ctrl + Mayús + C** copia su ruta. Las flechas
  mueven la selección y **Esc** cierra. También hay botones para abrir la ubicación y copiar la ruta.
- En sus ajustes: el **orden** (nombre, fecha de modificación, ruta o tamaño), mostrar u ocultar
  **carpetas**, **buscar también en la ruta**, **ocultar la papelera de reciclaje** y si la ventana se
  cierra al hacer clic fuera. También muestra si Everything está en marcha, con botón para iniciarlo.
- Al instalarla, si Everything no está instalado, lo instala con winget (el MSI oficial, con su
  servicio de indexado): Windows pide **permisos de administrador una vez** y, si se rechazan, la
  instalación se cancela. Si ya lo tenías, no pide nada. La tarea arranca Everything en la bandeja al
  iniciar sesión (es el que atiende las búsquedas); la ventana vive en el gestor, así que abre al instante.
- Desinstalar la herramienta no desinstala Everything (se quita desde Configuración > Aplicaciones).
- **Actualizaciones**: la última versión se lee de [voidtools.com](https://www.voidtools.com/downloads/) y se
  actualiza con winget. Como pide permisos de administrador, no se actualiza sola: avisa en su tarjeta y en su
  página, y al pulsar **Actualizar** Windows pregunta (Everything se cierra un momento y vuelve a la bandeja).

### La Estantería

- App de escritorio propia (`tools/estanteria/app`, [Tauri 2](https://tauri.app): WebView2 + Rust) que reutiliza el visor
  compartido del repo [estanteria](https://github.com/ikerlorente11/estanteria) (`viewer/`): inicio con seguir leyendo,
  novedades y series; biblioteca con búsqueda; visor de cómic (una o dos páginas, tira vertical, zoom, sentido manga) y
  de libros (letra, interlineado, márgenes, temas); notas, subrayados y marcadores, todo guardado en El Archivador.
- También lee archivos de este PC (carpetas añadidas como bibliotecas, o abiertos con doble clic o arrastrados):
  cómics cbz, cbr, cb7 y cbt (páginas jpg, png, webp, gif, avif, bmp y jxl; el jxl se pasa a jpg), pdf, djvu/djv
  y libros epub, mobi/azw/azw3, fb2, fbz (o `.fb2.zip`) y txt, con su portada. El instalador asocia cbz, cbr, cb7, cbt,
  djvu, djv, epub, mobi, azw, azw3, fb2 y fbz (pdf como alternativa; txt no, para no quitársela al Bloc de notas).
- Es un lector local por defecto: sin conectar nada lee los archivos de este PC. En «Bibliotecas → Añadir» se conecta
  El Archivador (dirección, usuario y una **contraseña de aplicación**, que va al almacén de credenciales de Windows;
  una dirección que no responde no se guarda) y, en Catálogos, catálogos públicos, OPDS y las fuentes de Suwayomi
  (eligiendo qué idiomas de cada extensión se ven).
- Descargas: una carpeta a elegir en Ajustes (por defecto `Descargas\La Estantería`). Lo de los catálogos va en
  `<serie>/`, las copias para leer sin conexión en `<nombre de la biblioteca>/<su carpeta en El Archivador>/`: un
  cómic o un PDF baja entero (varios a la vez, se pueden cancelar) y las páginas se sacan o se pintan aquí. Lo que
  solo usa la app (fichas, portadas, páginas preparadas) queda en `%LOCALAPPDATA%\com.ikerlorente11.estanteria\offline`.
  Al cambiar de carpeta se mueve todo (las ids, y con ellas el progreso, no cambian).
- Subir a El Archivador una carpeta de este PC: solo lo que falta allí (se mira antes), varios a la vez, en la carpeta
  de su serie; se puede cancelar.
- El CI compila el instalador en Windows cuando cambia `tools/estanteria/app` y, con una etiqueta `estanteria-v<versión>`,
  lo publica en Releases; la herramienta descarga la última release y la instala para el usuario actual (sin admin).
  El gestor ve las releases nuevas solo (ver [Actualizaciones](#actualizaciones)): publicar una versión de la app **no
  necesita subir `VERSION`** de PC Toolkit. Si está abierta, ni la actualización automática ni reinstalar la herramienta
  la cierran; el botón Actualizar de su página sí.
  Para publicar una versión nueva: subir `version` en `src-tauri/tauri.conf.json`, `package.json`, `Cargo.toml` y
  `Cargo.lock`, mover el visor (`estanteria-viewer` en `package.json` y `pnpm-lock.yaml`) al commit del repo estanteria
  y añadir sus novedades a `viewer/src/lib/changelog.ts` (las enseña Ajustes → Acerca de), y etiquetar.
- Desarrollo: `cd tools/estanteria/app && pnpm install && pnpm tauri dev` (hace falta Rust y las herramientas de
  compilación de C++ de Visual Studio); solo la parte web, `pnpm dev` en el navegador. Para probar un visor aún sin
  publicar, `ESTANTERIA_VIEWER=<carpeta viewer/ del repo estanteria>` (ver `vite.config.ts`).
- Biblioteca Telegram: necesita las credenciales de la app en la API de Telegram (un `api_id` y un `api_hash` de
  [my.telegram.org](https://my.telegram.org), una pareja para la app, no por persona). **No van en el repo** (es
  público): se meten al compilar como `VITE_TELEGRAM_API_ID` y `VITE_TELEGRAM_API_HASH`. En local, en
  `tools/estanteria/app/.env.local` (ignorado por git):
  ```
  VITE_TELEGRAM_API_ID=<api_id>
  VITE_TELEGRAM_API_HASH=<api_hash>
  ```
  En el CI, como secretos del repo `TELEGRAM_API_ID` y `TELEGRAM_API_HASH` (Settings → Secrets and variables →
  Actions), que el paso del instalador pasa con esos nombres. Sin ellas la app compila igual, sin biblioteca Telegram.
  Quedan dentro del instalador (como en cualquier cliente de Telegram): lo que no debe salir es la sesión de cada
  persona, que se guarda en el almacén de credenciales de Windows (cuenta `viewer:<clave>` del servicio «La
  Estantería»; un secreto cabe hasta 1280 caracteres UTF-16, 2560 bytes, y una sesión ronda 350-400).

### El Puntero

- App de escritorio propia (`tools/puntero/app`, Tauri 2) que vive en la bandeja y deja que el móvil, con la app
  [El Puntero](https://github.com/ikerlorente11/puntero) de Android, controle el ratón y el teclado del PC por la red
  local: touchpad con gestos, botones, modo aire (giroscopio), teclado en directo, multimedia y volumen, ventanas y
  apps, webs, portapapeles y encendido. El protocolo está en `PROTOCOL.md` del repo puntero.
- **Emparejar**: su ventana (botón Emparejar de la portada, o el icono de la bandeja) enseña un QR y un código de 6
  cifras; el móvil escanea el QR o, si encuentra el PC en la red, pide el código. Solo se puede emparejar con la
  ventana abierta, y el código cambia cada 10 minutos, tras emparejar y tras 5 intentos fallidos. Los móviles
  emparejados se quitan desde la misma ventana (el que esté conectado se desconecta al momento).
- Todo va cifrado (NaCl secretbox, XSalsa20-Poly1305) con una clave por móvil: lo que se escribe, contraseñas
  incluidas, no viaja en claro. Escucha en el puerto 47810 (TCP); si Windows lo tiene reservado (Hyper-V, WSL y
  Docker reservan bloques de miles de puertos al arrancar, sin que `netstat` los enseñe), pasa al 27810, al 37810 o
  al que dé Windows, y se queda con ese (el QR lleva el puerto, y el móvil busca en los tres). La primera vez Windows
  pregunta si puede usar la red: hay que permitirlo. Si el firewall no deja entrar al móvil en la red actual (red
  «pública», o se cerró esa pregunta), la ventana lo avisa con un botón para permitirlo (pide administrador).
- El puntero va a posiciones absolutas (donde está más lo que se mueve el dedo), así que no le suma la aceleración
  de Windows a la del móvil. Si el móvil se desconecta con un botón o una tecla pulsados, se sueltan solos.
  No puede controlar ventanas que se ejecutan como administrador (Windows no deja), ni la pantalla de bloqueo.
- La tarea la arranca oculta al iniciar sesión (quita el «Iniciar con Windows» propio de la app, que es para quien
  la instala sin PC Toolkit); al desactivar la herramienta se cierra. Datos: `%APPDATA%\com.ikerlorente11.puntero\puntero.json`
  (id del PC, puerto y móviles emparejados con sus claves).
- El CI compila el instalador cuando cambia `tools/puntero/app` y, con una etiqueta `puntero-v<versión>`, lo publica en
  Releases. Para publicar una versión nueva: subir `version` en `src-tauri/tauri.conf.json`, `package.json`,
  `Cargo.toml` y `Cargo.lock`, y etiquetar. Actualizarla la cierra y la vuelve a arrancar en la bandeja.
- Desarrollo: `cd tools/puntero/app && pnpm install && pnpm tauri dev`; tests `cargo test --lib` en `src-tauri`.
  Con un build de depuración, `PUNTERO_DEV_LINK=<archivo>` deja el emparejado abierto y escribe ahí el enlace del QR
  (y el código en `<archivo>.code`), para los tests de extremo a extremo del repo puntero.

### El Reproductor

- App de escritorio propia (`tools/reproductor/app`, Tauri 2) que reutiliza el paquete compartido `reproductor-player`
  del repo [reproductor](https://github.com/ikerlorente11/reproductor) (el mismo que la web de El Archivador).
- **Sin servidor:**
  - Lee la música de las carpetas elegidas (por defecto Música). Rust lee las etiquetas con lofty y guarda un índice que
    solo relee lo que cambia.
  - Letras de un `.lrc` o de LRCLIB.
  - Teclas multimedia, abrir canciones desde el Explorador y soltar canciones o carpetas en la ventana.
- **Motor de descargas:** soundlift y el servicio de El Reproductor en modo local, congelados.
  - Se descarga aparte de las releases `motor-v*` del repo reproductor y arranca con la app en 127.0.0.1, con una clave
    que solo conoce la app.
  - Con él la app es El Reproductor tal cual, sin cargar ningún servidor: buscar en el catálogo, seguir artistas,
    bajar discos y canciones, listas.
  - La música va a `Música\El Reproductor`. yt-dlp se actualiza solo.
- **Servidor propio** (Ajustes › Servidor): se conecta con la contraseña de siempre, y la app se crea una contraseña
  de aplicación y solo guarda esa.
  - Toda la música de la nube por WebDAV, por rangos, a través de Rust.
  - Guardar discos y listas en el equipo (sin conexión).
  - Historial y «seguir escuchando» entre dispositivos.
- **Bibliotecas** (Ajustes › Bibliotecas): Subsonic (Navidrome, Airsonic, Gonic, Ampache…) y Jellyfin. Sus canciones
  se juntan con las del equipo.
- **Mini reproductor** (`src/lib/mini.ts`): la misma ventana hecha una tarjeta sin marco y siempre encima (la portada, los
  controles, la cola, las listas, los artistas y la información de la canción), o encogida en una barra como el widget
  del móvil. Recuerda dónde y cómo se dejó, y vuelve a la app con su tamaño y su sitio.
- **Información de las canciones** (ⓘ): todos sus artistas, su disco, la fecha, el BPM y la discográfica, preguntados a
  Deezer con el fetch de Tauri (sin servidor; una canción sin id de Deezer se busca por artista y título).
- **Tema** (Ajustes › Apariencia): claro, oscuro o el de Windows; la barra de título va con él.
- **Sonido** (Ajustes › Sonido y Ecualizador; el circuito de Web Audio está en el paquete): igualar el volumen y quitar
  los silencios (cada canción se mide la primera vez), ecualizador de 10 bandas, volumen extra con limitador y la salida
  (`setSinkId`). Windows solo nombra sus salidas a una página con permiso de micrófono: `on_permission_request` se lo da
  a la de la app (solo el micrófono), que lo pide y lo suelta al momento.
- **La ventana** (`src-tauri/src/window.rs`): seguir sonando al cerrar (Ajustes › Ventana) con el icono en la bandeja y
  su menú; los botones ⏮ ⏯ ⏭ en la vista previa de la barra de tareas (`ITaskbarList3`, con iconos dibujados en Rust).
  La página dice lo que suena (`media_state`) y recibe los botones con el evento `media` (`src/lib/media.ts`).
- **Escuchar sin descargar** (`src-tauri/src/yt.rs`): lo que no tienes suena desde YouTube Music por `media://…/y/q`
  (buscado por ISRC o por artista, título y duración; su audio pedido como el cliente de visionOS de yt-dlp y servido
  por trozos); `yt_prepare` prepara las canciones de la página para que suenen al momento.
- **Copias de la nube en el equipo** (`src-tauri/src/cloud.rs`): `offline_get` las pone en una cola y `offline_cancel`
  la vacía (lo ya copiado se queda); `offline_remove` saca de la cola lo que borra.
- **Actualizaciones:** se actualiza sola si no la gestiona PC Toolkit, es decir, si no existe la tarea
  `PcToolkitReproductor`.
- **Publicar una versión nueva:**
  - El CI compila el instalador cuando cambia `tools/reproductor/app` y, con una etiqueta `reproductor-v<versión>`,
    lo publica en Releases.
  - Hay que subir `version` en `src-tauri/tauri.conf.json`, `package.json`, `Cargo.toml` y `Cargo.lock`, con sus
    novedades en Ajustes.
  - El paquete se fija a un commit del repo reproductor en `package.json` y `pnpm-lock.yaml`.

### El Archivador

- App de escritorio propia (`tools/archivador/app`, Tauri 2 + Vue) para la nube de
  [El Archivador](https://github.com/ikerlorente11/el_archivador) (OpenCloud), con el aspecto Fresco de su web. Vive en
  la bandeja; el icono lleva un punto de color si sincroniza, está en pausa o algo necesita atención.
- **Panel de la bandeja** (`src-tauri/src/panel.rs`, `src/Panel.vue`), como el de MEGA:
  - Un clic en el icono (con el botón izquierdo o el derecho) lo abre en la esquina de la barra de tareas; se cierra
    al pinchar fuera o con Esc. Doble clic abre la ventana completa. No hay menú de Windows: pausar, las pantallas de
    la app y salir están en el menú «⋯» del panel.
  - Enseña cómo va todo («Al día», «Subiendo 2 · 8 MB/s», cuánto queda) y avisa si una carpeta necesita que la mires
    (borrados por confirmar, detenida, conflictos).
  - **Actividad**: lo que se está subiendo y bajando, con su progreso, y lo último terminado. Un clic en algo terminado
    lo enseña en su carpeta.
  - **Carpetas**: las sincronizadas, con su estado y un botón para sincronizar ya. Abajo, el almacenamiento usado del
    espacio personal.
  - Es una segunda ventana de la misma página, creada oculta al arrancar para que salga al momento.
    `el-archivador.exe --panel` también lo abre. En desarrollo, `ARCHIVADOR_PANEL=1` lo abre al arrancar y no lo
    cierra al perder el foco (para verlo mientras se usa el PC).
- **Sin ventanas de Windows**: elegir archivos o carpetas de este PC y las preguntas («¿Borrar…?», «¿Dejar de
  sincronizar…?») son diálogos de la propia app (`src/lib/dialogs.ts`, `src/components/LocalPicker.vue`; el Rust lista
  las carpetas y los discos en `src-tauri/src/local.rs`), no los de Windows, que no pegan con su aspecto.
- **Historial**: las 150 últimas transferencias terminadas se guardan en
  `%LOCALAPPDATA%\com.ikerlorente11.archivador\history.json`, así que el panel y la ventana las siguen enseñando
  después de reiniciar (lo que quedaba en cola sin terminar no se guarda: las carpetas sincronizadas lo rehacen solas).
- **Cuenta**: dirección, usuario y contraseña. Con la contraseña la app se crea una contraseña de aplicación
  («El Archivador · <PC>», un año) y solo guarda esa, en el almacén de credenciales de Windows (servicio «El
  Archivador»). **Dirección en casa** opcional (`http://192.168.1.202:8040`): si responde, las transferencias van por
  ahí, sin pasar por el túnel de Cloudflare (unas dos veces más rápido).
- **Nube**: los espacios (personal, proyectos, compartidos) y sus carpetas; subir, descargar, nueva carpeta,
  renombrar, borrar (a la papelera de la nube), ver en la web y **enlace público** de solo lectura (la nube exige
  contraseña: la app genera una y enseña las dos cosas para copiarlas).
- **Transferencias** (`src-tauri/src/transfers.rs`): cola con 3 a la vez (1-8) y límite de velocidad opcional.
  - Hasta 90 MB, un PUT; más, por TUS en trozos de 10 MB (Cloudflare corta a partir de 100 MB), que reanuda desde
    donde se cortó.
  - Lo que se baja se escribe en `nombre.~archivador` (oculto), se reanuda con rangos y se renombra al acabar, con su
    fecha.
  - Pausar, reanudar y cancelar cada una o todas, y reintentar las fallidas. Lo que subes y bajas a mano y no terminó
    no se reanuda al volver a abrir la app (la cola de las carpetas sincronizadas se rehace sola).
- **Enviar a**: un acceso directo en `SendTo` (Ajustes › Windows) abre la app con los archivos y pregunta a qué
  carpeta de la nube van. Lo mismo al soltar archivos en la ventana fuera de la vista Nube.
- **Carpetas sincronizadas** (`src-tauri/src/sync/`): parejas carpeta del PC ↔ carpeta de la nube, cada una en su
  hilo.
  - **Modos**: en los dos sentidos, solo subir (copia de seguridad) o solo bajar.
  - **Diario** en SQLite (`%LOCALAPPDATA%\com.ikerlorente11.archivador\sync.db`): lo acordado en la última
    sincronización de cada archivo. Con él, `reconcile.rs` (una función pura, con sus tests) decide qué hacer
    mirando los dos lados.
  - **Cambios**: en el PC, ReadDirectoryChangesW agrupado 2 s. En la nube, el etag de la raíz cada 30 s, y solo se
    baja por las carpetas cuyo etag cambió. Un recorrido completo cada hora.
  - **Movimientos**: se detectan por el `fileid` de la nube y el id de archivo de NTFS, así que renombrar una carpeta
    es un MOVE, no borrar y volver a subir.
  - **Conflictos**: si un archivo cambió en los dos lados (y su SHA1 no coincide), la copia del PC pasa a
    `nombre (conflicto <PC> AAAA-MM-DD HH.MM).ext` y se guardan las dos.
  - Lo que se borra en el PC por la nube va a la Papelera de Windows; lo que se borra en la nube, a su papelera.
- **Salvaguardas**:
  - Si la carpeta del PC desaparece (un disco desconectado), la pareja se detiene: nunca es «borrado todo».
  - Si se van a borrar en la nube más de 50 archivos, o 10 o más que sean el 20 % de la carpeta, se pregunta antes:
    borrarlos allí o recuperarlos aquí.
  - Lo que se está escribiendo (modificado hace menos de 3 s) espera a la siguiente ronda.
  - Los nombres que Windows no admite y los que solo cambian en mayúsculas se quedan solo en la nube, con un aviso.
  - Nunca se sincronizan `desktop.ini`, `Thumbs.db`, `~$*`, `.~lock.*`, temporales ni las descargas a medias, más
    las exclusiones de cada pareja.
- **Qué carpetas se sincronizan**: en las opciones de cada pareja, un árbol con las carpetas de la nube (se despliega
  a demanda) donde se quita la marca a las que no se quieren en el PC. Se guardan como ruta desde la raíz de la pareja
  (`/Lectura`, `/Salud/Pruebas`): esa carpeta y lo que tiene dentro, en los dos lados. En «Avanzado» siguen los
  patrones a mano: un nombre sin `/` delante (`node_modules`) vale en cualquier carpeta, y con comodines (`*.bak`).
- **Iconos de las carpetas de la nube**: con una carpeta seleccionada, el botón de la paleta le pone un icono (Música,
  Documentos, Imágenes, Lectura…). Se guarda en la propia carpeta de la nube (propiedad WebDAV `icon` del espacio de
  nombres `http://elarchivador.pistation.dev/ns`), así que lo ven también la web y la app de Android, y otros PC.
- **Icono en el Explorador** (`folder_icon.rs`): la carpeta del PC de cada pareja lleva el icono de El Archivador, como
  las de OneDrive o MEGA: un `desktop.ini` oculto y de sistema que apunta al icono del exe, y la carpeta marcada de solo
  lectura (lo que hace que el Explorador lo lea; no impide escribir). Se pone al arrancar la pareja y se quita al
  dejar de sincronizarla. Un `desktop.ini` que ya estuviera (de otro programa o de Windows) no se toca, y nunca se sube.
  Además, cada pareja sale en el panel de navegación del Explorador con ese icono, como MEGA o Dropbox: un CLSID del
  usuario (`{5E1A7C0D-A2C1-4B8E-9F3A-<id de la pareja>}`) con `System.IsPinnedToNameSpaceTree` y su `TargetFolderPath`,
  en `Explorer\Desktop\NameSpace`. rustyfiles y Files leen esas claves y la ponen entre las nubes con su icono; lo que
  se ancla en su propia barra lateral lo pintan siempre con su icono de carpeta.
- La tarea la arranca oculta al iniciar sesión; con la tarea, la app no pone su propio «Iniciar con Windows». La
  tarjeta de la portada enseña lo que la app escribe en
  `%LOCALAPPDATA%\com.ikerlorente11.archivador\status.json` («Al día», «Subiendo 3 · 12 MB/s», «2 conflictos»…).
  Configuración: `%APPDATA%\com.ikerlorente11.archivador\archivador.json`.
- **Actualizaciones:** se actualiza sola si no la gestiona PC Toolkit, es decir, si no existe la tarea
  `PcToolkitArchivador`. El instalador también está en la release «descargas» (`ElArchivador-Setup.exe`).
- **Linux (también Steam Deck):** es un AppImage, `ElArchivador.AppImage` en la release «descargas». Al abrirla se pone en el
  menú y deja un servicio de systemd del usuario que trabaja sin ventana; se actualiza sola. Lo compila el CI
  (`linux-app.yml`) con la misma etiqueta que el instalador de Windows.
- **Publicar una versión nueva:** subir `version` en `src-tauri/tauri.conf.json`, `package.json`, `Cargo.toml` y
  `Cargo.lock`, y etiquetar `archivador-v<versión>`. El CI compila el instalador cuando cambia `tools/archivador/app`.
- **Desarrollo:** `cd tools/archivador/app && pnpm install && pnpm tauri dev`; tests `cargo test --lib` en
  `src-tauri`.
  - Los de `sync/e2e.rs` simulan dos PC contra un OpenCloud de verdad: subida por TUS, edición, renombrar carpeta,
    conflicto, borrado, carpeta desaparecida y borrado masivo.
  - Se saltan si no se define `ARCHIVADOR_TEST_URL`. Para lanzarlos, un OpenCloud desechable
    (`opencloudeu/opencloud:9.1.1` con `IDM_CREATE_DEMO_USERS=true`, `PROXY_ENABLE_BASIC_AUTH=true` y `auth-app`) y
    `ARCHIVADOR_TEST_URL=https://localhost:9200 ARCHIVADOR_INSECURE=1` (usuario `alan`/`demo`; `ARCHIVADOR_INSECURE`
    acepta su certificado, solo en depuración).

### Juegos

- **Juegos**: lista de ejecutables (por defecto, The Binding of Isaac: `isaac-ng.exe`). Para añadir
  uno, ábrelo y elígelo en **Elegir un programa abierto**, o escribe el nombre de su `.exe`.
- Cada juego tiene dos opciones:
  - **Desactivar el HDR mientras está abierto**: se apaga solo en la pantalla del juego (la elegida
    para la ventana sin bordes o, si no, en la que esté su ventana) y se vuelve a encender al cerrarlo
    (también al desactivar la herramienta). Si ya estaba apagado, no se toca.
  - **Ventana sin bordes a pantalla completa**: con el juego en modo ventana, le quita los bordes y
    lo coloca ocupando la **pantalla** elegida. Si el juego vuelve a poner el borde, se corrige solo
    en un segundo. Para cambiarlo de pantalla: deja el ratón **arriba del todo** en su pantalla y
    sale una barra con **◀ ▶** (como la barra de tareas al bajarlo), o **Ctrl + Alt + P** (pasa el juego
    abierto a la siguiente), **Win + Mayús + ← / →** o el selector de su tarjeta; se recuerda para la
    próxima vez.
  - **Mostrar la barra de tareas al bajar el ratón**: deja 1 píxel libre abajo. Si la ventana ocupa la
    pantalla entera, Windows la trata como pantalla completa y no saca la barra oculta encima.
- **HDR ahora**: interruptor por pantalla para cambiarlo a mano (como **Win + Alt + B**).

### Monitor

Una ventanita encima de todo con los datos del perfil activo, una línea por grupo (FPS, CPU, GPU, RAM,
disco, red, PC) o todo en una fila. Los valores se ponen en amarillo o rojo cuando algo se pasa (temperatura
alta, pocos FPS, batería baja...). La memoria y la de vídeo salen con su total (**19,0 /32 GB**).

- **Al pasar el ratón** por un dato o por el nombre de su grupo sale qué es (p. ej., qué son el tiempo por
  fotograma y el «1%»), cuánto marca ahora, el máximo y el mínimo desde que se abrió la ventana y, según el
  dato, más detalle: memoria libre, el programa del que son los FPS, el nombre de la gráfica...

- **Moverla**: arrástrala con el ratón (desde cualquier punto) a cualquier sitio de cualquier pantalla; cerca de un borde se pega a él.
  Recuerda dónde está **en cada perfil**, y si crece (más datos, números más largos) crece hacia dentro de la
  pantalla. Si desconectas la pantalla en la que estaba, pasa a la más cercana. También hay botones para
  llevarla a una esquina.
- **Siempre encima**: no roba el foco al juego al pulsarla, no sale en Alt + Tab y se vuelve a poner
  encima cada segundo. No puede salir encima de los juegos en **pantalla completa exclusiva** (los que
  cambian la resolución): ponlos en ventana sin bordes (la herramienta **Juegos** lo hace sola).
- **Perfiles**: Juegos (FPS, CPU, GPU, VRAM, RAM), Trabajo (CPU, RAM, disco y red, en una fila) y Completo
  (todo), y los que crees o dupliques. Cada uno con sus datos, disposición, tamaño, fondo, sitio y atajo
  (**Ctrl + Shift + Alt + 1, 2, 3...**): el atajo de un perfil lo muestra y, si ya se ve, lo oculta.
  **Ctrl + Shift + Alt + O** pasa al siguiente y **Ctrl + Alt + O** la muestra u oculta. En la portada hay
  un desplegable con los perfiles y «Ocultar». En la página del Monitor, cada perfil tiene **Mostrar** y **Editar**: Editar abre su
  página (nombre, atajo, qué datos salen, aspecto, esquina, duplicar o borrar) y la ventana lo enseña mientras
  tanto, para ver los cambios al momento.
- **Dejar pasar los clics**: los clics van a lo que haya debajo (mientras tanto no se puede arrastrar).
- **Actualizar cada** medio segundo, 1 o 2 segundos. Solo se lee lo que muestra el perfil.
- **Solo lo que el PC sabe dar**: un dato que este PC no ha dado nunca (la batería en un sobremesa, el
  ventilador de una gráfica que no lo dice...) no sale en la ventana, y aparece solo en cuanto llegue. Se
  apunta en `data\monitor\seen.txt`, y el editor del perfil avisa de los que este PC aún no ha dado.

Lo que se lee sin permisos: uso de CPU (y frecuencia), memoria, disco, red y batería con los contadores de
Windows; uso de la GPU y VRAM de cualquier tarjeta, y en las **NVIDIA** también temperatura, consumo,
frecuencia y ventilador (NVML, del propio driver). Lo que necesita administrador lo lee una tarea aparte
(`PcToolkitMonitorSensors`) que la ventana lanza sin aviso de UAC y que se cierra sola con ella:

- **Temperatura, consumo y frecuencia real de la CPU, ventiladores y temperatura de los discos** (y de las
  GPU que no son NVIDIA), con [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor)
  (MPL 2.0) y su driver [PawnIO](https://pawnio.eu), que se instala con winget. En los **ThinkPad**, cuyo
  ventilador no ve LibreHardwareMonitor, las rpm se leen (solo leer) del controlador interno de Lenovo.
- **FPS, tiempo por fotograma y 1 % más lentos** del programa en primer plano, con
  [PresentMon](https://github.com/GameTechDev/PresentMon) (Intel, MIT). Si el programa no pinta nada (una
  ventana quieta), no hay FPS que medir y sale «–».

Al instalar el Monitor se pide permiso de administrador **una vez** para instalar PawnIO, descargar esas dos
herramientas (versiones fijas, comprobadas con SHA-256) en `%ProgramFiles%\PC Toolkit\Monitor`, donde solo
los administradores pueden cambiarlas, y registrar esa tarea. Si no se da, el Monitor funciona sin esos
datos y se puede repetir con **Activarlos** en su página. Al desinstalarlo se quita todo menos PawnIO, que
usan otros programas (se quita desde Configuración → Aplicaciones).

### Keyboard Sound

- **Sonido**: pato, rana, maullido, "ahh" o "yiahhh"; al elegirlo se reproduce una muestra.
- **Volumen**: el de los sonidos, sin cambiar el del sistema.
- **Probar**: campo para escribir y escuchar el sonido y el volumen elegidos.
- **Iniciar con Windows**: si está desactivado, solo suena mientras la herramienta esté activada (es el
  mismo interruptor que en Ajustes → Aplicaciones de arranque).

### LocalSend

- Con la herramienta activada, **LocalSend se inicia oculto en la bandeja** al iniciar sesión para que
  el PC aparezca en el móvil y pueda recibir archivos. En la portada sale con qué nombre lo ven los demás
  dispositivos.
- **Enviar** (portada) o **Enviar archivos...** (ajustes): eliges los archivos y LocalSend se abre con
  ellos listos para mandarlos. **Clic derecho > Enviar a > LocalSend** en el Explorador hace lo mismo
  (se puede quitar en sus ajustes; es el mismo acceso que crea la opción "Menú contextual" de LocalSend).
- Al instalarla, si LocalSend no está instalado, lo instala con winget **para el usuario actual, sin
  permisos de administrador**. La primera vez que recibe, Windows puede preguntar si le permites
  acceder a la red: acéptalo para las redes privadas.
- Al desactivarla deja de iniciarse solo y se quita de **Enviar a**; si está abierto no se cierra (podría
  estar pasando archivos). Desinstalar la herramienta no desinstala LocalSend.
- **Actualizaciones**: mira la última release de [LocalSend en GitHub](https://github.com/localsend/localsend/releases)
  y lo actualiza con winget. Si solo está oculto en la bandeja, se cierra, se actualiza y se vuelve a abrir oculto
  (también en automático); con su ventana abierta, la actualización automática espera a que la cierres. Si winget
  todavía no tiene la versión recién publicada, se vuelve a intentar en la siguiente revisión.

### Exploradores: rustyfiles y Arke

- Son dos herramientas, una por explorador, para probarlos y quedarte con el que quieras. **Solo puede haber uno
  activo**: al activar uno, el otro se desactiva solo (`"exclusive": "explorador"` en su `tool.json`) y le
  devuelve las carpetas.
- **Activado**, las carpetas (también el «Mostrar en carpeta» de otros programas) y **Win + E** se abren en ese
  explorador. Se hace solo para tu usuario (`HKCU\Software\Classes`: `Folder\shell\open`, `Folder\shell\explore` y el
  `CLSID` de Win + E), sin permisos de administrador. **Desactivado** o desinstalado, todo vuelve al Explorador de
  Windows; el explorador sigue instalado y se puede abrir a mano. Su página dice quién abre ahora las carpetas y,
  si otro programa se las ha quedado, tiene un botón **Recuperar**.
- **rustyfiles** y **Arke** se descargan de su última versión estable en GitHub, se comprueba que coinciden con el
  SHA-256 publicado y se instalan para el usuario; después **se actualizan solos**. No están firmados: Windows o
  algún antivirus pueden avisar.
- **rustyfiles**: al instalarse cambia por su cuenta los diálogos Abrir y Guardar de todos los programas por los
  suyos, y en su primer arranque se haría predeterminado sin preguntar. La herramienta quita lo primero y evita lo
  segundo, y borra el acceso del escritorio que deja su instalador. Esos diálogos, su modo de escritorio (Inicio,
  dock) y su arranque con Windows se pueden encender en sus Ajustes; son experimentales.
- **Arke** se maneja con sus propios ajustes (`open_folders_in_arke` y `win_e_opens_arke` en
  `%APPDATA%\Arke\settings.json`) y `arke --restore-explorer` para devolverlo todo. Activado, se queda en segundo
  plano al iniciar sesión (se puede quitar en Aplicaciones de arranque). Al desactivarlo se cierra con sus
  ventanas: si siguiera abierto, volvería a quedarse con las carpetas.

### Filee

- Activada, **Filee se queda en la bandeja** y arranca al iniciar sesión (su propia entrada `Filee` de la clave
  Run, la que enciende su opción `--start-with-windows=on`; sale en Aplicaciones de arranque). Hace falta para el
  círculo de formatos al arrastrar con **Ctrl** y para las carpetas vigiladas.
- **Convertir** (portada) o **Convertir archivos...** (ajustes): eliges los archivos y sale el círculo de formatos.
  **Clic derecho › Convertir con Filee** (en Windows 11, en «Mostrar más opciones»; el menú principal se enciende en
  Filee › Ajustes › General y pide administrador una vez) y **Enviar a** funcionan aunque no esté en la bandeja.
- Al instalarla, si Filee no está, descarga su última versión estable de GitHub, comprueba el SHA-256 publicado y la
  instala **para el usuario actual, sin permisos de administrador** (`/CURRENTUSER`), con el menú contextual y el
  comando `filee` en el PATH, sin acceso en el escritorio. Está firmado y **se actualiza solo**.
- Vídeo, audio, Office antiguo y libros electrónicos necesitan motores (FFmpeg, LibreOffice, calibre...) que Filee
  descarga cuando hacen falta; la primera vez que arranca pregunta cuáles quieres.
- Al desactivarla, Filee se cierra (`--quit`) y deja de arrancar solo; sigue instalado y su menú contextual sigue
  ahí. Desinstalar la herramienta no desinstala Filee.

### Partidas

- **App independiente** (`tools/saves/app`, Tauri 2): funciona sola, sin PC Toolkit, y sus ajustes están dentro (sistemas,
  carpeta, cuántas copias y cada cuánto). Aquí solo se instala, se actualiza, arranca con Windows y se abre: con el botón
  **Abrir** o con **Ctrl + Alt + G**. Vive en la bandeja; al cerrar la ventana sigue guardando.
- La primera vez busca las tiendas y los emuladores del PC y hace la primera copia de todas las partidas. Después vigila
  sus carpetas: cuando las de un juego cambian y llevan 30 segundos quietas, guarda una **versión nueva** (como mucho una
  cada 30 minutos por juego; se puede elegir). Repasa todo al arrancar, cada 3 horas, al cerrar un juego de Steam y al
  aparecer un juego nuevo en un emulador.
- Enseña los juegos **por plataforma**. Las carátulas salen de Steam (de su caché, de su web o de los accesos que crea Steam ROM Manager para los emuladores) o de la imagen que elijas.
- **Línea de tiempo** de cada juego, dibujada como en Git. Cada punto puede llevar nombre, etiquetas (Historia terminada,
  Terminado, 100 %, Antes del jefe... o las tuyas) y una nota. **Guardar punto** hace una copia al momento con su nombre.
- **Volver a un punto** deja las partidas justo como estaban. Lo de ahora se guarda antes, y lo creado después va a la
  papelera. No deja hacerlo con el emulador o el juego de Steam abierto. Si Steam pregunta luego por la nube, elige los
  archivos de este PC.
- **Ramas**: si vuelves a un punto que tiene más copias detrás, lo que juegues desde ahí va a una rama nueva y lo otro se
  queda. **Crear rama desde aquí** lo hace desde cualquier punto. Para pasar de una a otra, pulsa su nombre arriba.
- **Cuántas se guardan**: al menos 20, 50, 100 o 200 por juego (la mayoría solo ocupa lo que ha cambiado). No se borran nunca
  las que tienen nombre, etiqueta o nota, las marcadas con «No borrar nunca», el final de cada rama ni los puntos de los
  que salen.
- **Juegos de PC**: los encuentra [Ludusavi](https://github.com/mtkennerly/ludusavi) (MIT), con una lista de dónde guarda
  cada juego que se actualiza sola. También salen los desinstalados que dejaron sus partidas.
- **Emuladores**: PCSX2, DuckStation, RPCS3, shadPS4, KytyPS5, SharpEmu, Eden, Eglantine, Citron, Sudachi, Suyu, yuzu,
  Ryujinx, Dolphin, Cemu, Azahar, Citra, Lime3DS, PPSSPP, Vita3K, Xenia y RetroArch. Los busca en las carpetas
  `Emuladores`, `Emulators` o `Emulation` de cada disco y en las de tu usuario; si está en otro sitio, añade su
  carpeta. Cada juego lleva su historial, menos las **tarjetas de memoria** (PS1, PS2 y GameCube), que se guardan y se
  restauran enteras, y Ryujinx y Xenia, con todas sus partidas juntas. Los estados rápidos (*savestates*) no se copian.
- Si solo se sabe el código de un juego, se le puede cambiar el nombre. Para un juego que no salga, se añade la carpeta
  de sus partidas.
- Las copias van a `Partidas guardadas`, en tu carpeta de usuario; mejor cámbiala a otro disco o a una carpeta de tu
  nube. Son `.zip` normales, y los nombres, etiquetas y ramas van al lado, en `.partidas`. Al desinstalar la app se
  quedan ahí.
- Por dentro: el motor son los scripts de `app/src-tauri/engine` (van en el instalador). `watch.ps1` vigila mientras la app
  está en marcha y `action.ps1` hace lo que pide la ventana. Ludusavi se descarga la primera vez, con su huella comprobada.
- **Linux (también Steam Deck):** es un AppImage, `Partidas.AppImage` en la release «descargas». Al abrirla se pone en el
  menú y deja un servicio de systemd del usuario que trabaja sin ventana; se actualiza sola. El motor es el de
  `src-tauri/src/engine` (Rust), con los mismos archivos que el de PowerShell. Con la carpeta de copias compartida, los
  equipos llevan un solo historial.
- El CI compila el instalador cuando cambia `tools/saves/app` y, con una etiqueta `partidas-v<versión>`, lo publica en
  Releases. Para una versión nueva: subir `version` en `src-tauri/tauri.conf.json`, `package.json`, `Cargo.toml` y
  `Cargo.lock`, y etiquetar.
- Desarrollo: `cd tools/saves/app && pnpm install && pnpm tauri dev` (con `pnpm dev`, en el navegador con juegos inventados).
  `PARTIDAS_DATA` la lleva a otra carpeta de datos y `PARTIDAS_HIDDEN=1` la arranca sin ventana ni icono, para probar. Ojo:
  con otros datos, las partidas que encuentra siguen siendo las de verdad.

### Sonidos de dispositivos

- Un sonido para **conectar** y otro para **desconectar**, elegidos de la biblioteca (o el
  predeterminado de Windows, o sin sonido); al elegirlo suena una muestra.
- **Volumen** propio para estos sonidos (se aplica a una copia del sonido, sin tocar el volumen
  del resto de sonidos del sistema).
- **Probar** reproduce los sonidos que Windows tiene configurados en ese momento.
- No hay proceso en segundo plano: cambia los sonidos del sistema de tu usuario y los
  vuelve a aplicar al iniciar sesión. Al desactivarla o desinstalarla vuelven los de Windows.

### Traductor

- **Ctrl + Alt + T** (o el botón **Abrir** de la portada) abre una ventana abajo a la derecha, en la esquina;
  el mismo atajo o **Esc** la cierran. Se puede arrastrar por la cabecera.
- Traduce **mientras escribes** y **detecta el idioma**. Si el texto ya está en el idioma de destino, lo
  traduce al **alternativo** (por defecto: a español y, si ya está en español, a inglés).
- Para palabras sueltas muestra **otras traducciones** por categoría (sustantivo, verbo...).
- **Intro** traduce ya, **Mayús + Intro** añade una línea, **Ctrl + Intro** copia la traducción y cierra,
  **Ctrl + Mayús + S** (o la flecha doble) intercambia los idiomas. Los idiomas tienen buscador.
- En sus ajustes, los **idiomas por defecto** (desde cuál, a cuál y el alternativo) y si se cierra al hacer
  clic fuera. Lo que se cambie en la ventana dura hasta cerrarla.
- Usa el servicio de Google Translate (sin cuenta ni clave), así que necesita Internet. No hay proceso en
  segundo plano: la ventana vive en el gestor y por eso abre al instante.

### Jarvis

- **Ctrl + Alt + J**: suena un pitido y te escucha hasta que te callas; lo transcribe con Whisper, lo piensa
  con un modelo de Ollama a través de OpenJarvis y te lo dice con la voz elegida. Si lo pulsas mientras
  habla, se calla. Recuerda los últimos turnos durante 5 minutos, por si quieres seguir la conversación.
  Mientras hablas ya carga el modelo, y con una gráfica NVIDIA Whisper va en ella: responde en menos de un
  segundo y medio desde que te callas.
- **Voz en tu PC** (gratis y sin internet, con acento de España): Dave (por defecto), Sharvard (mujer u
  hombre) con [Piper](https://github.com/rhasspy/piper), o Dora y Alex con Kokoro.
- **Voz de ElevenLabs** (más natural, gasta créditos): Daniel, George, Brian, Lily, Sara Martin u **otra voz**
  pegando su enlace o ID de [elevenlabs.io/voices](https://elevenlabs.io/voices). Hace falta su **clave**
  (solo con el permiso *Text to Speech*), que se guarda cifrada para tu usuario de Windows. Las voces de la
  biblioteca (como Sara Martin) necesitan un plan de pago para usarse por API; si una voz falla, habla Dave.
  **Modelo de ElevenLabs**: Multilingüe v2 (la más natural) o Flash v2.5 (responde antes y gasta la mitad).
- **Probar voz** la escucha al momento.
- **Modelo de IA**: cualquiera de los que tengas en Ollama (por defecto, qwen3:8b).
- **Abrir chat de voz**: abre el chat de OpenJarvis (`jarvis chat --voice`) con la misma voz y modelo.
- La instalación no pide administrador: usa Python 3.10-3.13 (si no hay, instala el 3.13 para tu usuario),
  crea un entorno propio con OpenJarvis y las voces locales (con NVIDIA, también CUDA para Whisper), instala Ollama si falta y descarga qwen3:8b si no tienes ningún
  modelo (la primera vez son varios GB). Al desinstalarla se borran su entorno, las voces y el modelo de Whisper;
  Ollama y sus modelos se quedan, por si los usas para otras cosas.

> Los sonidos de Keyboard Sound y de Sonidos de dispositivos proceden de
> [myinstants.com](https://www.myinstants.com), recortados y normalizados.

> Los cascos con receptor USB (p. ej. Razer Barracuda X) solo "se encienden" para
> Windows al enchufar el receptor: con los cascos apagados el receptor sigue
> apareciendo como un dispositivo activo y no avisa de nada (comprobado también por
> su canal HID). Para esos, usa el cambio rápido o Ctrl + Alt + A.

## Actualizar y desinstalar

```powershell
# Actualizar (o Ajustes › Actualizaciones en el gestor, que también puede hacerlo solo)
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/ikerlorente11/pc-toolkit/main/install.ps1))) -Update

# Desinstalar todo (o desde Configuración > Aplicaciones > PC Toolkit)
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\PcToolkit\app\uninstall.ps1"
```

## Cómo está hecho

```
install.ps1 / uninstall.ps1   instalador global
core/Toolkit.psm1             funciones comunes (estado, activar, instalar...)
core/run-hidden.vbs           lanza scripts de PowerShell sin ventana
manager/PcToolkit.ps1         gestor: icono de bandeja + panel WPF (theme.xaml, flyout.xaml)
core/tool-action.ps1          ejecuta instalar/activar/actualizar... en segundo plano para el gestor
core/update-check.ps1         busca versiones nuevas de PC Toolkit y de las apps, en segundo plano
setup/                        PCToolkit-Setup.exe (C#; se compila con setup/build.ps1)
tools/<id>/                   una carpeta por herramienta
```

Se instala en `%LOCALAPPDATA%\PcToolkit` (fuera de OneDrive):
`app\` con el código, `data\<id>\` con la configuración y los logs de cada herramienta y `cache\` con el
código C# de las herramientas ya compilado (`Import-ToolkitType`: se compila una vez y, si cambia, otra; se puede borrar).

Cada herramienta es una **tarea programada** de Windows (con el nombre que diga su
`tool.json`): sin tarea = no instalada, tarea deshabilitada = desactivada.

### Añadir una herramienta nueva

Crea `tools/<id>/` con:

| Archivo | Obligatorio | Qué hace |
|---|---|---|
| `tool.json` | sí | `id`, `name`, `icon` (código hex de un icono de Segoe Fluent Icons), `summary` (3-4 palabras para la portada), `category` (tema con el que se agrupa en la portada: Sonido, Escritorio, Juegos, Apps), `description`, `task` (nombre de la tarea), `process` (regex de su script si se queda en marcha), `log` (nombre del log en su carpeta de datos), `installNote` (opcional: aviso junto al botón Instalar si no se instala "para el usuario, sin admin"), `exclusive` (opcional: grupo de herramientas de las que solo puede haber una activa; al activar una se desactivan las demás del grupo) |
| `install.ps1` | sí | Registra la tarea programada (usa `New-HiddenTaskAction` de `core/Toolkit.psm1`). Si integra un programa de otro fabricante, lo instala con `Install-WingetPackage` (`-Elevated` si necesita admin: Windows pregunta) y cuenta el progreso con `Set-ToolStatus` |
| `settings.ps1` | no | Página de ajustes dentro del panel; usa los helpers descritos al principio de `manager/PcToolkit.ps1` (nada de ventanas de Windows). Puede abrir subpáginas propias con `$script:ToolSubPage` |
| `home.ps1` | no | Bloque dentro de su tarjeta en la portada del panel (mismos helpers). Su firma (`$script:HomeSignatures['<id>']`) se mira cada 2 s con el panel abierto: que sea barata (`Test-ProcessRunning` en vez de `Get-Process`) |
| `*.cs` | no | Código C# que necesite: cárgalo con `Import-ToolkitType '<Tipo>' -Path ...` (se compila una sola vez) en vez de `Add-Type` |
| `hotkey` en `tool.json` | no | `{ "keys": "Ctrl+Alt+A", "script": "x.ps1" }`: atajo global mientras esté activa (el usuario puede cambiarlo; se guarda en `data\hotkeys.json`); el script devuelve el texto del aviso (si no devuelve nada, no hay aviso) |
| `startup` en `tool.json` | no | Si tiene algo que arrancar al iniciar sesión (sale en Ajustes → Aplicaciones de arranque): `"task"` si su tarea arranca al iniciar sesión (el gestor le quita o le pone ese disparador), o `{ "exe": "%LOCALAPPDATA%\\...\\app.exe", "args": "..." }` para abrir esa app; con `startupDetail`, el texto bajo su interruptor |
| `disable.ps1` | no | Deja el sistema como estaba al desactivarla |
| `update.ps1` + `"updates": true` en `tool.json` | no | Si instala un programa con versiones propias: con `-Action info` devuelve `Installed` (versión instalada), `InUse` (está abierto y actualizarlo obligaría a cerrarlo) y `Elevated` (actualizarlo pide admin: entonces nunca se actualiza solo); con `-Action latest`, la última versión publicada (pocas llamadas a la red); con `-Action update`, lo actualiza y devuelve la versión nueva (con `-Auto`, sin cerrarlo nunca). El gestor añade la sección Actualizaciones y lo revisa con los demás (ver `core/Toolkit.psm1`) |

El gestor y el instalador la detectan solos. Sube `VERSION` para que los PCs
instalados vean la actualización del código de PC Toolkit (las apps con `update.ps1` no lo necesitan).

## Licencia

Puedes usar, modificar y compartir este proyecto libremente para fines **no comerciales**.
No está permitido venderlo ni ganar dinero con él. Ver [LICENSE](LICENSE) (PolyForm Noncommercial 1.0.0).
