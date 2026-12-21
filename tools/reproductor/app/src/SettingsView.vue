<template>
  <SettingsMenu :sections="sections">
    <template #music>
      <section class="rd-box">
        <h2>Carpetas de este equipo</h2>
        <p class="rp-muted rp-small">El Reproductor lee las canciones de estas carpetas (y de sus subcarpetas). Las que cambien se vuelven a leer solas al abrir la app.</p>
        <ul v-if="lib.roots.length" class="rd-roots">
          <li v-for="r in lib.roots" :key="r">
            <i class="rp-i rp-i-folder" aria-hidden="true"></i>
            <span class="rp-ellipsis" :title="r">{{ r }}</span>
            <span class="rp-muted rp-small">{{ countIn(r) }} canciones</span>
            <button class="rp-mini" title="Dejar de leer esta carpeta (no se borra nada)" @click="remove(r)"><i class="rp-i rp-i-close" aria-hidden="true"></i></button>
          </li>
        </ul>
        <p v-else class="rp-muted">Ninguna carpeta: añade la tuya.</p>
        <div class="rd-actions">
          <button class="rp-btn rp-primary" @click="add"><i class="rp-i rp-i-folder-add" aria-hidden="true"></i> Añadir carpeta</button>
          <button class="rp-btn" :disabled="lib.scanning" @click="device.backend.scan()">
            <span v-if="lib.scanning" class="rp-spin"></span><i v-else class="rp-i rp-i-refresh" aria-hidden="true"></i> Volver a leer
          </button>
          <span class="rp-muted rp-small">
            <template v-if="lib.scanning && lib.progress.total">Leyendo {{ lib.progress.done }} de {{ lib.progress.total }}…</template>
            <template v-else>{{ lib.tracks.length }} canciones · {{ device.albums.length }} discos · {{ device.artists.length }} artistas</template>
          </span>
        </div>
        <p v-if="lib.error" class="rp-banner rp-banner-error">{{ lib.error }}</p>
      </section>
      <section class="rd-box"><LibrariesSettings :libraries="libraries" /></section>
    </template>
    <template #sound>
      <section class="rd-box"><SoundSettings /></section>
    </template>
    <template #eq>
      <section class="rd-box"><EqualizerPanel /></section>
    </template>
    <template #playback>
      <section class="rd-box"><PlaybackSettings /></section>
    </template>
    <template #downloads>
      <section class="rd-box">
        <p class="rp-muted rp-small">Sin servidor, El Reproductor busca y baja la música a este equipo con su propio motor de descargas: todo ocurre aquí.
          <template v-if="server">Ahora mismo, conectado a tu servidor, lo que bajas va a tu nube.</template></p>
        <template v-if="es.status?.installed">
          <p class="rp-small">
            Motor {{ es.status.installed.replace(/^motor-v/, '') }}
            <span class="rp-muted"> · yt-dlp {{ es.status.ytdlp || es.status.info?.ytdlp || '—' }}<template v-if="es.status.running"> · en marcha</template></span>
          </p>
          <p class="rp-small">Se guardan en <a href="#" :title="es.status.music_dir" @click.prevent="engine.backend.openMusicDir()">{{ es.status.music_dir }}</a></p>
          <div class="rd-actions">
            <button class="rp-btn" @click="chooseDir(false)"><i class="rp-i rp-i-folder-open" aria-hidden="true"></i> Cambiar carpeta</button>
            <button class="rp-btn" :disabled="checking" title="Buscar una versión más nueva de yt-dlp (YouTube cambia a menudo)" @click="updateYtdlp">
              <span v-if="checking" class="rp-spin"></span><i v-else class="rp-i rp-i-refresh" aria-hidden="true"></i> Actualizar yt-dlp</button>
            <button v-if="engine.updatable" class="rp-btn rp-primary" :disabled="es.installing" @click="engine.install()">
              <span v-if="es.installing" class="rp-spin"></span> Instalar el motor {{ es.latest!.tag.replace(/^motor-v/, '') }}</button>
          </div>
        </template>
        <p v-else class="rp-muted rp-small">El motor aún no está instalado: se instala la primera vez que entras en «Descargar música».</p>
        <p v-if="es.error" class="rp-banner rp-banner-error">{{ es.error }}</p>
      </section>
    </template>
    <template #karaoke>
      <section class="rd-box">
        <p class="rp-muted rp-small">Para cantar, cada canción se prepara antes de que le toque: se le quita la voz (queda la instrumental) y se
          saca su melodía, para puntuarte. Lo hace el paquete karaoke, aquí en este equipo, mientras los demás cantan.</p>
        <template v-if="ks.status?.installed">
          <p class="rp-small">Paquete {{ ks.status.installed.replace(/^karaoke-v/, '') }}<span class="rp-muted"> · {{ ritmo }}</span></p>
          <p class="rp-small">{{ ks.status.cache.canciones }} {{ ks.status.cache.canciones === 1 ? 'canción preparada' : 'canciones preparadas' }}:
            ocupan {{ fmtBytes(ks.status.cache.bytes) }} de {{ fmtBytes(ks.status.cache.limite) }}<span v-if="ks.status.cache.limite < ks.status.cache.elegido"
            class="rp-muted"> (el disco anda justo de espacio)</span></p>
          <div class="rp-chips" role="radiogroup" aria-label="Espacio para las canciones preparadas">
            <button v-for="l in limites" :key="l" :class="['rp-chip', { on: limiteElegido === l }]" role="radio" :aria-checked="limiteElegido === l"
                    @click="karaoke.setLimite(l)">{{ fmtBytes(l) }}</button>
          </div>
          <p class="rp-muted rp-small">Al llenarse se borran las que hace más tiempo que no se cantan (nunca las de la cola). Tampoco pasa de la décima
            parte del espacio libre del disco.</p>
          <div class="rd-actions">
            <button class="rp-btn" :disabled="!ks.status.cache.canciones" @click="vaciar"><i class="rp-i rp-i-delete" aria-hidden="true"></i> Vaciar</button>
            <button v-if="karaoke.updatable" class="rp-btn rp-primary" :disabled="ks.installing" @click="karaoke.install()">
              <span v-if="ks.installing" class="rp-spin"></span> Instalar el paquete {{ ks.latest!.tag.replace(/^karaoke-v/, '') }}</button>
          </div>
        </template>
        <template v-else>
          <p class="rp-muted rp-small">El paquete karaoke aún no está instalado<template v-if="ks.latest"> (se descargan {{ fmtBytes(ks.latest.size) }})</template>.</p>
          <div class="rd-actions">
            <button class="rp-btn rp-primary" :disabled="ks.installing" @click="karaoke.install()">
              <span v-if="ks.installing" class="rp-spin"></span><i v-else class="rp-i rp-i-download" aria-hidden="true"></i> Instalar</button>
            <span v-if="ks.installing && ks.progress.total" class="rp-muted rp-small">{{ fmtBytes(ks.progress.done) }} de {{ fmtBytes(ks.progress.total) }}</span>
          </div>
        </template>
        <p v-if="ks.error" class="rp-banner rp-banner-error">{{ ks.error }}</p>
      </section>
    </template>
    <template #server>
      <section class="rd-box">
        <template v-if="server">
          <p>Conectado a <strong>{{ server.name || server.url }}</strong> como <strong>{{ server.username }}</strong>.</p>
          <p class="rp-muted rp-small">Ves la música de tu nube, lo que bajas va a ella y este equipo es uno más de tus dispositivos.</p>
          <div class="rd-actions"><button class="rp-btn" :disabled="busy" @click="leave">Desconectar</button></div>
        </template>
        <form v-else class="rd-form" @submit.prevent="join">
          <p class="rp-muted rp-small">Conecta un servidor de El Reproductor (el de tu Archivador) para ver toda la música de tu nube, bajar a ella y
            seguir escuchando en otros dispositivos.</p>
          <label>Dirección<input v-model.trim="form.url" class="rp-input" placeholder="https://elreproductor.ejemplo.com" required /></label>
          <label>Usuario<input v-model.trim="form.username" class="rp-input" autocomplete="username" required /></label>
          <label>Contraseña<input v-model="form.password" class="rp-input" type="password" autocomplete="current-password" required /></label>
          <label>Nombre <small class="rp-muted">(opcional)</small><input v-model.trim="form.name" class="rp-input" placeholder="El Archivador" /></label>
          <p class="rp-muted rp-tiny">La de tu cuenta de la nube. La app la usa una sola vez para crearse su propia contraseña de aplicación, que es la
            única que guarda (en el Administrador de credenciales de Windows). Puedes quitársela desde tu nube cuando quieras.</p>
          <div class="rd-actions"><button class="rp-btn rp-primary" :disabled="busy"><span v-if="busy" class="rp-spin"></span> Conectar</button></div>
        </form>
        <p v-if="error || serverError" class="rp-banner rp-banner-error">{{ error || serverError }}</p>
      </section>
    </template>
    <template #window>
      <section class="rd-box">
        <label class="rp-toggle">
          <span class="rp-toggle-text">
            <strong>Seguir sonando al cerrar</strong>
            <small class="rp-muted">Al cerrar la ventana, El Reproductor se queda en la bandeja del sistema (junto al reloj) y la música sigue.
              Desde su icono la vuelves a abrir, la pausas, pasas de canción o sales del todo.</small>
          </span>
          <input v-model="background" class="rp-switch-input" type="checkbox" role="switch" />
        </label>
      </section>
    </template>
    <template #look>
      <section class="rd-box">
        <div class="rp-chips rd-theme" role="radiogroup" aria-label="Tema">
          <button v-for="t in themes" :key="t.value" :class="['rp-chip', { on: theme === t.value }]" role="radio" :aria-checked="theme === t.value"
                  @click="theme = t.value">{{ t.label }}</button>
        </div>
        <p class="rp-muted rp-small">{{ theme === 'system' ? 'Claro u oscuro, como tengas Windows.' : theme === 'light' ? 'Siempre claro.' : 'Siempre oscuro.' }}</p>
      </section>
    </template>
    <template #about>
      <section class="rd-box">
        <p class="rp-muted rp-small">Versión {{ version || '—' }}.</p>
        <h3 class="rd-news-h">Novedades de la 0.8.12</h3>
        <ul class="rd-news">
          <li>Guardar en este equipo en un toque, aunque no esté en tu nube: en un disco, en cada canción o en un artista, el botón del equipo lo baja a tu nube y lo copia aquí solo en cuanto llega (también si cierras la app). El botón de la nube sigue para bajarlo solo a la nube.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.8.11</h3>
        <ul class="rd-news">
          <li>Buscador dentro de las listas largas (más de 10 canciones): por título, artista o disco, sin importar tildes ni mayúsculas; cada canción conserva su número y al pulsarla suena la lista entera desde ella.</li>
          <li>Los discos y artistas de una lista («Añadir también lo que saque», «Elegir discos», el orden) ya no ocupan la página: están en el «⋯» de la lista, en «Discos y artistas».</li>
          <li>El aviso «No hay letra» con «Generar letra» sale centrado, también en el minirreproductor mediano.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.8.4</h3>
        <ul class="rd-news">
          <li>Karaoke: las notas se llenan mientras las cantas (doradas si salen perfectas), «Ver la nota» en cuanto se acaban, el micro ya no coge ruiditos sueltos y el «uoooo» sin letra no cuenta.</li>
          <li>Karaoke: pestaña «Preparadas» con las canciones ya listas en este PC, para volver a cantarlas al momento; y las canciones de YouTube Music (como Bohemian Rhapsody) ya se preparan bien.</li>
          <li>«Añadir a lista» en cada fila de las listas, en la cola y en el reproductor; se ve qué lista está sonando; la barra lateral ocupa menos y las búsquedas no repiten canciones.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.8.3</h3>
        <ul class="rd-news">
          <li>Se actualiza sola también con PC Toolkit: en cuanto sale una versión nueva se descarga y te avisa («Reiniciar ahora», o se instala al cerrar).</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.8.2</h3>
        <ul class="rd-news">
          <li>«Me gusta» es el mismo en todos tus dispositivos (con tu servidor): lo que marcas aquí sale en el móvil, y al revés.</li>
          <li>Las canciones que suenan desde YouTube Music ya no pueden sonar como otra distinta: si no la encuentra, te dice que no está.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.8.1</h3>
        <ul class="rd-news">
          <li>Karaoke, en la barra lateral: participantes, una cola que se prepara sola en este PC (la canción sin voz, la voz y la melodía), el Escenario con la letra grande y las notas que avanzan, tu voz encima, puntuación de hasta 10 000 con estrellas y récords, duelo y dueto, y «Calibrar el sonido» para la tele. Se instala desde Ajustes › Karaoke.</li>
          <li>Vuelve el corazón: «Me gusta» en el reproductor y en las canciones, y «Me gusta» como la primera de tus listas.</li>
          <li>Si una canción que eliges no se puede reproducir, se queda en ella y te dice por qué (▶ la intenta otra vez), en vez de saltar a otras. Al ir de una a otra solas, se para tras tres fallos seguidos o sin conexión.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.7.2</h3>
        <ul class="rd-news">
          <li>«Tu banda sonora»: la última cifra de los números grandes (el 9 de «139 minutos») ya no sale cortada por la derecha.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.7.1</h3>
        <ul class="rd-news">
          <li>«Tu banda sonora»: los números grandes ya no salen cortados por abajo en pantalla grande.</li>
          <li>Lo que escuchas llega siempre a tu servidor: una entrada rara ya no puede atascar el envío, y lo de antes se vuelve a mandar una vez por si algo se quedó por el camino.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.7.0</h3>
        <ul class="rd-news">
          <li>«Tu banda sonora»: tu año en música, en historias (tus artistas, canciones, horas, rachas…), con un trozo de cada canción y una imagen para guardar o compartir. En diciembre sale en Inicio; los de otros años, en la barra lateral.</li>
          <li>Conectada a un servidor, junta lo que escuchas en todos tus dispositivos: este equipo, el móvil y la web.</li>
          <li>«Guardar imagen…» abre el «Guardar como…» de Windows, en Imágenes. En pantalla grande las tarjetas se reparten en dos mitades, y tiene su propio volumen (también con ↑/↓).</li>
          <li>Las listas sin carátula muestran una mezcla de las de sus canciones, y puedes ponerles una tuya: haz clic en la carátula de la lista o «⋯ › Poner una carátula».</li>
          <li>El minirreproductor mediano se mueve arrastrando desde cualquier parte, también con la letra abierta.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.6.3</h3>
        <ul class="rd-news">
          <li>Conectada a un servidor, abre al momento con tus listas como las dejaste (también sin conexión, con lo guardado en este equipo) y luego se pone al día; las listas largas se abren al instante.</li>
          <li>Buscador más cómodo: «Recientes» al tocar la caja y vuelve a tu última búsqueda.</li>
          <li>Lo que no se pudo guardar en este equipo sale en Descargas con el motivo y «Reintentar»; si se corta la red, se reintenta solo.</li>
          <li>Una canción que añades a una lista sale con las demás.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.6.2</h3>
        <ul class="rd-news">
          <li>Artistas: ▶, aleatorio y «Populares» también en los que Deezer no tiene «más escuchadas» (los nuevos, los de solo sencillos), sin tener nada suyo; y «Canciones» es toda su discografía, no solo lo descargado.</li>
          <li>ⓘ en cada artista y disco: fans, lanzamientos, género y artistas parecidos; del disco, quién sale, la fecha, la duración y la discográfica.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.6.1</h3>
        <ul class="rd-news">
          <li>Icono nuevo: un vinilo con ▶, también en la barra de tareas y la bandeja.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.6.0</h3>
        <ul class="rd-news">
          <li>Si ya tienes una canción (en este equipo o en tu nube), suena desde ahí aunque la hayas puesto desde el catálogo: antes de tirar de YouTube Music se busca la tuya.</li>
          <li>Cada canción dice dónde está: en este equipo, en tu nube o sin descargar (suena desde YouTube Music); cada disco y lista, cuánto tienes; cada botón de descargar, a dónde va.</li>
          <li>Las listas de tu servidor suenan enteras sin descargarlas; «Descargar en tu nube» en su menú, solo si lo quieres. Lo que se guarda en este equipo se puede parar.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.5.0</h3>
        <ul class="rd-news">
          <li>Escucha sin descargar: cualquier canción, disco, lista o artista del catálogo suena al momento desde YouTube Music, con ▶ y aleatorio en cada página, sin servidor.</li>
          <li>«Seguir» y «Guardar» ponen artistas, discos y listas de Deezer en tu biblioteca sin descargar nada (grupo «Discos» nuevo); «Descargar» (la nube) baja la música del artista y lo nuevo que saque. Con tu servidor, tu biblioteca es la misma en todos tus dispositivos.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.4.0</h3>
        <ul class="rd-news">
          <li>Sonido: todas las canciones igual de fuertes y sin silencios al principio y al final; ecualizador de 10 bandas con preajustes; volumen extra; elegir por dónde suena (altavoces, cascos, monitor…) y un ecualizador para cada salida (Ajustes › Sonido y Ecualizador).</li>
          <li>Temporizador para dormir (también al acabar la canción, con un fundido) y velocidad, en el botón de la luna; las canciones largas siguen donde las dejaste.</li>
          <li>Radio al acabar la cola: sigue con canciones parecidas que tienes. Calidad de Navidrome y Jellyfin (Ajustes › Reproducción).</li>
          <li>Seguir sonando al cerrar: la app se queda en la bandeja del sistema. Botones ⏮ ⏯ ⏭ en la vista previa de la barra de tareas. Minimizar y cerrar desde el mini reproductor.</li>
          <li>Atajos de teclado: espacio, Ctrl+←/→ (canción), Ctrl+↑/↓ (volumen), Mayús+←/→ (5 s); en el mini, las flechas solas.</li>
          <li>Con tu servidor, los ajustes de sonido, ecualizador, radio y calidad son los mismos en todos tus dispositivos.</li>
          <li>Ajustes en apartados, y botones de listas, artistas y discos más claros (lo menos usado, en «···»).</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.3.1</h3>
        <ul class="rd-news">
          <li>Mini reproductor: la letra (en el sitio de la portada) y el volumen, también en la barra pequeña, donde la rueda del ratón lo sube y lo baja.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.3.0</h3>
        <ul class="rd-news">
          <li>Mini reproductor (el botón junto al volumen): la app se hace una tarjeta siempre encima, donde la quieras, con la portada, los controles, la cola, tus listas y tus artistas. Con la flecha, aún más pequeña: una barra como el widget del móvil. Recuerda dónde y cómo la dejaste.</li>
          <li>Inicio: lo que más escuchas (tus listas y artistas), en grande y a un clic.</li>
          <li>Información de la canción (ⓘ en el reproductor): todos sus artistas, su disco, la fecha, el ritmo y la discográfica.</li>
          <li>Tema claro, oscuro o el de Windows (Ajustes › Apariencia).</li>
          <li>La cola, la letra y los dispositivos, dentro de la ventana; «Suena en otro dispositivo» solo cuando otro de tus dispositivos está sonando.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.2.1</h3>
        <ul class="rd-news">
          <li>Se actualiza sola si no la instalaste con PC Toolkit: baja la versión nueva y la instala al cerrar (o al pulsar «Reiniciar ahora»).</li>
          <li>Servidor propio se conecta con tu contraseña de siempre: la app se crea una contraseña de aplicación para este equipo y no guarda la tuya.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.2.0</h3>
        <ul class="rd-news">
          <li>Bibliotecas: añade tu Navidrome (o cualquier servidor Subsonic) o tu Jellyfin y sus canciones se juntan con las de este equipo.</li>
          <li>Conecta tu servidor de El Reproductor (Ajustes › Servidor) y verás toda la música de tu nube, que suena al momento sin bajarla entera. Lo que bajas va a tu nube.</li>
          <li>Este equipo es uno más de tus dispositivos: pásale lo que suena en el móvil o en la web, o llévatelo de aquí.</li>
          <li>Guarda discos y listas de tu nube en este equipo para escucharlos sin conexión; una lista «mantenida» guarda sola lo que le añadas.</li>
        </ul>
        <h3 class="rd-news-h">Novedades de la 0.1.0</h3>
        <ul class="rd-news">
          <li>La música de tus carpetas, por artistas, discos y carpetas, con sus portadas y sus letras (de un .lrc o de LRCLIB).</li>
          <li>Con el motor de descargas: El Reproductor como en El Archivador. Busca artistas, discos y canciones aunque no los tengas, sigue a tus artistas, baja discos y canciones a este equipo y haz listas que se completan solas.</li>
          <li>Las teclas multimedia del teclado, abrir canciones desde el Explorador y soltar canciones o carpetas en la ventana.</li>
        </ul>
      </section>
    </template>
  </SettingsMenu>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { EqualizerPanel, LibrariesSettings, PlaybackSettings, SettingsMenu, SoundSettings, fmtBytes, playbackSummary, eqSummary, soundSummary, type DeviceLibrary, type KaraokeProcesado, type LocalEngine, type RemoteLibraries } from 'reproductor-player'
import type { Connection } from './lib/server'
import { background } from './lib/media'
import { theme, type Theme } from './lib/theme'

const themes: { value: Theme; label: string }[] = [{ value: 'system', label: 'Sistema' }, { value: 'light', label: 'Claro' }, { value: 'dark', label: 'Oscuro' }]

const props = defineProps<{
  device: DeviceLibrary
  engine: LocalEngine
  karaoke: KaraokeProcesado
  libraries: RemoteLibraries
  version: string
  /** the server connected, if any */
  server: Connection | null
  serverError: string
  /** a saved server that could not be reached: its address and user, to write the password again */
  saved?: Connection | null
  connect: (c: Connection, password: string) => Promise<void>
  disconnect: () => Promise<void>
}>()
const form = reactive({ url: props.saved?.url || '', username: props.saved?.username || '', password: '', name: props.saved?.name || '' })
const busy = ref(false)
const error = ref('')
async function join() {
  busy.value = true
  error.value = ''
  try {
    await props.connect({ url: form.url, username: form.username, name: form.name }, form.password)
    form.password = ''
  } catch (err: any) { error.value = `No se pudo conectar: ${err?.message || err}` } finally { busy.value = false }
}
async function leave() {
  if (!window.confirm('¿Desconectar el servidor? La música de tu nube deja de verse aquí; no se borra nada.')) return
  busy.value = true
  try { await props.disconnect() } finally { busy.value = false }
}
const es = props.engine.state
const checking = ref(false)
async function chooseDir(reset: boolean) {
  try {
    const dir = await props.engine.backend.chooseMusicDir(reset)
    if (dir) await props.engine.refresh()
  } catch (err: any) { es.error = err?.message || String(err) }
}
async function updateYtdlp() {
  checking.value = true
  try { await props.engine.backend.updateYtdlp(true); await props.engine.refresh() } catch (err: any) { es.error = err?.message || String(err) } finally { checking.value = false }
}
onMounted(async () => { await props.engine.refresh().catch(() => {}); if (es.status?.installed) props.engine.findLatest() })
const ks = props.karaoke.state
onMounted(async () => { await props.karaoke.refresh().catch(() => {}); props.karaoke.findLatest() })
/** the cache's limits to choose from */
const limites = [2e9, 5e9, 10e9, 20e9]
const limiteElegido = computed(() => ks.status?.cache.elegido ?? null)
/** how fast this computer prepares a song (a song of 4 minutes) */
const ritmo = computed(() => {
  const v = ks.status?.velocidad
  if (!v) return 'aún no ha preparado ninguna canción'
  const s = Math.round(240 * v)
  return `prepara una canción de 4 minutos en ${s < 90 ? `${s} s` : `${Math.round(s / 60)} min`}`
})
async function vaciar() {
  if (!window.confirm('¿Borrar todas las canciones preparadas para el karaoke? Las de la cola se vuelven a preparar.')) return
  await props.karaoke.vaciar()
}
const lib = props.device.state
/** Ajustes' parts, each with a line of how it is now */
const sections = computed(() => [
  { key: 'music', title: 'Tu música', icon: 'rp-i-folder', note: `${lib.roots.length} ${lib.roots.length === 1 ? 'carpeta' : 'carpetas'} · ${lib.tracks.length} canciones` },
  { key: 'sound', title: 'Sonido', icon: 'rp-i-volume', note: soundSummary.value },
  { key: 'eq', title: 'Ecualizador', icon: 'rp-i-equalizer', note: eqSummary.value },
  { key: 'playback', title: 'Reproducción', icon: 'rp-i-play', note: playbackSummary.value },
  { key: 'downloads', title: 'Descargas', icon: 'rp-i-download', note: es.status?.installed ? `Motor ${es.status.installed.replace(/^motor-v/, '')}` : 'Motor sin instalar' },
  { key: 'karaoke', title: 'Karaoke', icon: 'rp-i-music', note: !ks.status?.installed ? 'Paquete sin instalar' : ks.status.cache.canciones === 1 ? '1 canción preparada' : `${ks.status.cache.canciones} canciones preparadas` },
  { key: 'server', title: 'Servidor', icon: 'rp-i-cloud', note: props.server ? `Conectado a ${props.server.name || props.server.url.replace(/^https?:\/\//, '')}` : 'Sin conectar' },
  { key: 'window', title: 'Ventana', icon: 'rp-i-computer', note: background.value ? 'Sigue sonando al cerrar' : 'Se cierra del todo' },
  { key: 'look', title: 'Apariencia', icon: 'rp-i-palette', note: themes.find((t) => t.value === theme.value)?.label },
  { key: 'about', title: 'El Reproductor', icon: 'rp-i-info', note: `Versión ${props.version || '—'}` }
])
const countIn = (root: string) => { const r = root.toLowerCase(); return lib.tracks.filter((t) => t.path.toLowerCase().startsWith(r)).length }
async function add() { try { await props.device.backend.addRoot() } catch (err: any) { lib.error = err?.message || String(err) } }
async function remove(root: string) {
  if (!window.confirm(`¿Dejar de leer «${root}»? Sus canciones salen de El Reproductor, pero no se borra ningún archivo.`)) return
  await props.device.backend.removeRoot(root)
}
</script>
