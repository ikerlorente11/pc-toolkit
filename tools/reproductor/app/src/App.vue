<template>
  <ReproductorShell :key="mode" :api="(server || local)?.api" :sl="(server || local)?.sl" :files="files" :device="device"
                    :engine="server ? null : engine" :offline="offline" :view="view" :navigate="navigate" music-root="Música"
                    :cloud-name="server ? server.connection.name || 'tu nube' : 'Windows'" :me="server ? me : undefined"
                    :where="server ? 'tu nube' : local ? 'este equipo' : undefined" :device-also="server || local ? engine.state.status?.music_dir : undefined"
                    :open-fetch="openFetch" :mini="mini" :mini-window="miniWindow" :karaoke="karaoke" :karaoke-pantallas="pantallas" :letras="letras">
    <template #settings>
      <SettingsView :device="device" :engine="engine" :karaoke="karaoke" :libraries="remotes" :version="version" :server="server?.connection || null" :server-error="serverError" :saved="savedServer"
                    :connect="connectServer" :disconnect="disconnectServer" />
    </template>
  </ReproductorShell>
  <UpdateBanner v-if="!mini" name="El Reproductor" />
  <div v-if="dropping && !mini" class="rd-drop">Suelta canciones para escucharlas, o carpetas para añadirlas a tu música</div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from 'vue'
import { getVersion } from '@tauri-apps/api/app'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import {
  Api, DeviceLibrary, KaraokeProcesado, LocalEngine, Offline, RemoteLibraries, ReproductorShell, withRemotes, Soundlift, deviceId, isAudioName, play, queryFromView, viewFromQuery, type Files, type Me, type View
} from 'reproductor-player'
import 'reproductor-player/ui.css'
import { openUrl } from '@tauri-apps/plugin-opener'
import { fetch as tauriFetch } from '@tauri-apps/plugin-http'
import { addRoot, desktopDevice, mediaUrl, openFile } from './lib/device'
import { desktopEngine } from './lib/engine'
import { desktopKaraoke, desktopLetras, desktopPantallas } from './lib/karaoke'
import { startMedia } from './lib/media'
import { desktopSystem } from './lib/system'
import { desktopMini } from './lib/mini'
import { desktopOffline } from './lib/offline'
import { connect, disconnect, resume, savedConnection, type Connection, type Server } from './lib/server'
import SettingsView from './SettingsView.vue'
import UpdateBanner from './UpdateBanner.vue'

/**
 * El Reproductor for Windows: the shared app (reproductor-player) over the music of this PC (the Rust side
 * indexes the chosen folders and serves the songs). With the download engine installed, it starts with the app and
 * the app is El Reproductor as on the server (its service runs in the engine, on this PC: search the catalogue,
 * follow artists, download albums and songs, playlists…), the engine's music folder standing for the cloud's
 * /Música. Connected to a server of El Reproductor (Ajustes › Servidor), it is that server's El Reproductor instead:
 * the cloud's music (played from its WebDAV through Rust), its downloads, its playlists, and this PC is one of the
 * user's devices. Where the app is lives in the window's hash (#v=album&…), so the mouse's back and forward buttons work.
 */
/** the user's music servers (Subsonic, Jellyfin; Ajustes › Bibliotecas), their passwords in the credential store */
const remotes = new RemoteLibraries({
  get: (key) => invoke<string | null>('secret_get', { account: `player:${key}` }),
  set: (key, value) => invoke('secret_set', { account: `player:${key}`, secret: value }),
  delete: (key) => invoke('secret_delete', { account: `player:${key}` })
}, (input, init) => tauriFetch(input, init), 'El Reproductor (escritorio)')
/** a fetch that reaches any site (the browser's would not): Deezer is asked a song's info with it */
const openFetch = (url: string, init?: RequestInit) => tauriFetch(url, init)
/** the mini player: this window made a small card, always on top, wherever it is put (lib/mini.ts) */
const mini = ref(false)
const miniWindow = desktopMini((on) => { mini.value = on })
/** this PC's music, and the libraries' joined to it (each one more folder) */
const device = new DeviceLibrary(withRemotes(desktopDevice(), remotes))
/** soundlift and the El Reproductor service on this PC: the app downloads music by itself (no server does the work) */
const engine = new LocalEngine(desktopEngine())
/** the karaoke's heavy work on this PC: each song of its queue separated and measured before it is sung */
const karaoke = new KaraokeProcesado(desktopKaraoke())
/** the lyrics written on this PC by the karaoke pack (and corrected by hand) */
const letras = desktopLetras()
/** its stage: on the TV in a window of its own when there is another screen, else over this window at full screen */
const pantallas = desktopPantallas()
/** El Reproductor's service and soundlift of the engine, once it runs (then the app shows El Reproductor's pages) */
const local = shallowRef<{ api: Api; sl: Soundlift } | null>(null)
async function startLocal() {
  if (local.value || engine.state.starting || server.value) return
  try {
    const r = await engine.start()
    const api = new Api(`http://127.0.0.1:${r.rp_port}`, Api.bearer(() => r.token))
    const sl = new Soundlift(`http://127.0.0.1:${r.port}`, () => '')
    api.fetch = sl.fetch = engine.backend.fetch
    local.value = { api, sl }
  } catch (_) { /* the error shows in Descargar música and Ajustes */ }
}
// installed now (from «Descargar música»): it starts at once
watch(() => engine.state.status?.installed, (installed) => { if (installed) startLocal() })
// started again on other ports (the music folder changed in Ajustes, a newer engine): the pages follow it
watch(() => engine.state.status?.running?.rp_port, (port, before) => {
  if (before && port !== before) { local.value = null; if (engine.state.status?.installed) startLocal() }
})
// What it downloads goes to a folder that must be in the library (by default inside Música, which already is):
// once the engine runs (the folder exists), it is added if it is outside the library's folders.
watch(() => engine.state.status?.running && engine.state.status.music_dir, (dir) => { if (dir) addRoot(dir).catch(() => {}) })
const version = ref('')

// ---- a server of its own (El Archivador's El Reproductor) ----
const server = shallowRef<Server | null>(null)
const serverError = ref('')
/** the server saved, when connecting to it failed (Ajustes offers it again, with its address and user filled in) */
const savedServer = ref<Connection | null>(null)
/** songs of the server's cloud kept on this PC (copied into the engine's music folder, played from there) */
const offline = new Offline(desktopOffline())
/** which El Reproductor the pages show: the server's, the engine's of this PC, or none (only this PC's music) */
const mode = computed(() => (server.value ? 'server' : local.value ? 'local' : 'device'))
async function connectServer(c: Connection, password: string) {
  server.value = await connect(c, password, me.name)
  serverError.value = ''
}
/** The saved server asked (where its cloud is, the app's password still good). Opened already: it stays even without
 *  connection (its pages say so); only a password no longer good takes it away, to write it again in Ajustes. */
async function checkServer(saved: Connection, opened: Server | null) {
  try {
    const checked = await connect(saved, undefined, me.name)
    if (!opened) server.value = checked
  } catch (err: any) {
    serverError.value = `No se pudo conectar con ${saved.url}: ${err?.message || err}`
    savedServer.value = saved
    if (opened && err?.status === 401 && server.value === opened) server.value = null
  }
}
async function disconnectServer() {
  if (server.value) await disconnect(server.value.connection)
  server.value = null
  if (engine.state.status?.installed) startLocal()
}
/** This PC among the user's devices (once connected to a server): «Escritorio · NOMBRE-DEL-PC». */
const me = reactive<Me>({ id: deviceId(), name: 'Escritorio', kind: 'desktop' })
invoke<string>('device_name').then((n) => { if (n) me.name = `Escritorio · ${n}` }).catch(() => {})

/** The Rust side says "404" for what is not there: the pages expect `status: 404`. */
const failed = (err: unknown) => Object.assign(new Error(String(err)), { status: String(err) === '404' ? 404 : undefined })
/** The songs: this PC's by their id in the index; El Reproductor's by their path, in the server's cloud (WebDAV,
 *  through Rust) or in the engine's music folder. */
const files: Files = {
  stream: true,
  prepare(songs) {
    const wanted = songs.filter((s) => s.stream).map((s) => ({ artist: s.stream!.artist, title: s.stream!.title, d: s.stream!.duration || 0, isrc: s.stream!.isrc || '' }))
    if (wanted.length) invoke('yt_prepare', { songs: wanted }).catch(() => {})
  },
  async list(dir) {
    try { return await invoke(server.value ? 'cloud_list' : 'music_list', { dir }) } catch (err) { throw failed(err) }
  },
  async remove(path) {
    try { await invoke(server.value ? 'cloud_remove' : 'music_remove', { path }) } catch (err) { throw failed(err) }
  },
  async play(song) {
    if (song.device) return { url: device.backend.fileUrl(song.device) }
    // a song one does not have (no file of it here nor in the cloud): Rust finds it on YouTube Music and relays its
    // audio (src-tauri/src/yt.rs)
    if (song.stream && !song.path) {
      const q = new URLSearchParams({ artist: song.stream.artist, title: song.stream.title, d: String(Math.round(song.stream.duration || 0)),
                                      ...(song.stream.isrc ? { isrc: song.stream.isrc } : {}) })
      return { url: mediaUrl(`y/q?${q}`) }
    }
    return { url: mediaUrl((server.value ? 'w' : 'm') + song.path.split('/').map(encodeURIComponent).join('/')) }
  }
}

const readHash = (): View => viewFromQuery(Object.fromEntries(new URLSearchParams(location.hash.replace(/^#/, ''))))
const view = ref<View>(readHash())
function navigate(next: View, replace = false) {
  const hash = '#' + new URLSearchParams(queryFromView(next)).toString()
  if (replace) history.replaceState(null, '', hash)
  else if (hash !== location.hash) history.pushState(null, '', hash)
  view.value = next
}
const onPop = () => { view.value = readHash() }

/** Links meant for a new tab (a song on YouTube, a source's page) open in the system's browser. */
function onLink(e: MouseEvent) {
  const a = (e.target as HTMLElement)?.closest?.('a[target="_blank"]') as HTMLAnchorElement | null
  if (!a || !/^https?:/.test(a.href)) return
  e.preventDefault()
  openUrl(a.href).catch(() => {})
}

/** A song opened from the Explorer: on its own, or with the rest of its album when it is in the library. */
async function playPath(path: string) {
  try {
    const track = await openFile(path)
    const album = device.album(device.song(track).albumKey || '')
    const songs = album?.tracks.some((t) => t.id === track.id) ? device.songs(album.tracks) : [device.song(track)]
    play(songs, songs.find((s) => s.device === track.id) || songs[0], false)
  } catch (err: any) {
    console.error(err)
  }
}

// ---- dropping songs (to play) or folders (to add) on the window ----
const dropping = ref(false)
let unlisten: (() => void)[] = []
onMounted(async () => {
  startMedia()
  desktopSystem()
  window.addEventListener('popstate', onPop)
  document.addEventListener('click', onLink, true)
  version.value = await getVersion().catch(() => '')
  // the server saved, if any (else the engine of this PC, if installed): at once, as it was left (its lists, what is
  // kept on this PC), also without connection; then it is checked
  const saved = await savedConnection().catch(() => null)
  const quick = saved ? await resume(saved).catch(() => null) : null
  if (quick) server.value = quick
  const checked = saved ? checkServer(saved, quick) : null
  await device.start().catch((err) => { device.state.error = String(err) })
  remotes.start()
  await checked
  if ((await engine.refresh().catch(() => null))?.installed && !server.value) startLocal()
  const launched = await invoke<string | null>('launch_path')
  if (launched) playPath(launched)
  unlisten.push(await listen<string>('open-file', (e) => playPath(e.payload)))
  unlisten.push(await getCurrentWebview().onDragDropEvent(async (e) => {
    const p = e.payload
    if (p.type === 'enter' || p.type === 'over') { dropping.value = true; return }
    dropping.value = false
    if (p.type !== 'drop') return
    const songs = p.paths.filter((x) => isAudioName(x))
    for (const dir of p.paths.filter((x) => !isAudioName(x) && !/\.[a-z0-9]{2,4}$/i.test(x))) await addRoot(dir).catch(() => {})
    if (songs.length) playPath(songs[0])
  }))
})
onBeforeUnmount(() => {
  window.removeEventListener('popstate', onPop)
  document.removeEventListener('click', onLink, true)
  unlisten.forEach((u) => u())
})
</script>
