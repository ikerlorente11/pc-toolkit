/** The karaoke's heavy work as the Rust side does it (src-tauri/src/karaoke.rs): the karaoke pack, downloaded apart the
 *  first time, separates each song of the queue and measures its melody; what it leaves is served by `media` (k/…). */
import { invoke } from '@tauri-apps/api/core'
import { emit, listen } from '@tauri-apps/api/event'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'
import { PhysicalPosition, availableMonitors, currentMonitor, getCurrentWindow } from '@tauri-apps/api/window'
import type { AlmacenLetras, CanalEscenario, CancionKaraoke, KaraokeBackend, KaraokeStatus, LetraGuardada, LetraMotor, Mensaje, MetaCancion, PantallasKaraoke, Pedido, Preparada,
              PedidoLetra, Trabajo } from 'reproductor-player'
import { mediaUrl } from './device'

function escuchar<T>(evento: string, fn: (p: T) => void): () => void {
  let off: (() => void) | null = null
  listen<T>(evento, (e) => fn(e.payload)).then((u) => { off = u })
  return () => off?.()
}

export function desktopKaraoke(): KaraokeBackend {
  return {
    status: () => invoke<KaraokeStatus>('karaoke_status'),
    latest: () => invoke<{ tag: string; size: number }>('karaoke_latest'),
    install: () => invoke<string>('karaoke_install'),
    onInstallProgress: (fn) => escuchar('karaoke-progress', fn),
    setCola: (pedidos: Pedido[]) => invoke<Trabajo[]>('karaoke_cola', { pedidos }),
    estados: (claves: string[]) => invoke<Trabajo[]>('karaoke_estados', { claves }),
    reintentar: (clave: string) => invoke('karaoke_reintentar', { clave }),
    onTrabajo: (fn) => escuchar('karaoke-trabajo', fn),
    async cancion(clave: string): Promise<CancionKaraoke | null> {
      const c = await invoke<{ ruta: string; meta: MetaCancion } | null>('karaoke_cancion', { clave })
      if (!c) return null
      return { instrumental: mediaUrl(`${c.ruta}/instrumental.opus`), voz: mediaUrl(`${c.ruta}/voz.opus`), melodia: mediaUrl(`${c.ruta}/melodia.json`), meta: c.meta }
    },
    preparadas: () => invoke<Preparada[]>('karaoke_preparadas'),
    borrarPreparada: (clave: string) => invoke('karaoke_preparada_borrar', { clave }),
    setLimite: (bytes: number | null) => invoke('karaoke_cache_limite', { bytes }),
    vaciar: () => invoke('karaoke_cache_vaciar'),
    cantando: (si: boolean) => invoke<void>('karaoke_cantando', { si }),
    // the lyrics no source has, written by the pack (Whisper on the separated voice)
    letras: {
      estado: () => invoke<{ puede: boolean; modelo: boolean }>('karaoke_letras_estado'),
      generar: (pedido: PedidoLetra) => invoke<Trabajo>('karaoke_letra', { pedido }),
      estadoDe: (clave: string) => invoke<Trabajo | null>('karaoke_letra_estado', { clave }),
      cancelar: (clave: string) => invoke<void>('karaoke_letra_cancelar', { clave }),
      resultado: (clave: string) => invoke<LetraMotor | null>('karaoke_letra_resultado', { clave }),
      onTrabajo: (fn) => escuchar('karaoke-letra', fn)
    }
  }
}

/** The lyrics written on this PC (src-tauri/src/letras.rs), apart from the karaoke's cache. */
export function desktopLetras(): AlmacenLetras {
  return {
    leer: (clave: string) => invoke<LetraGuardada | null>('letras_leer', { clave }),
    guardar: (clave: string, letra: LetraGuardada) => invoke<void>('letras_guardar', { clave, letra }),
    borrar: (clave: string) => invoke<void>('letras_borrar', { clave }),
    todas: () => invoke<LetraGuardada[]>('letras_todas')
  }
}

// ---- the stage: on the TV (a window of its own on the other screen) or over the app's window ----

/** The stage's window: its label, and the hash the page opens with to be the stage instead of the app. */
export const ESCENARIO = 'escenario'
export const esEscenario = () => location.hash === `#${ESCENARIO}`

/** Messages between the table's window and the stage's, as Tauri events (every window of the app hears them). */
function canal(): CanalEscenario {
  return {
    enviar: (m: Mensaje) => { emit('karaoke-escenario', m).catch(() => {}) },
    escuchar: (fn) => escuchar<Mensaje>('karaoke-escenario', fn)
  }
}

/** How this app shows the stage: another screen gets a window of its own, at full screen; with one, the window itself. */
export function desktopPantallas(): PantallasKaraoke {
  return {
    canal: canal(),
    async abrirFuera() {
      const yo = getCurrentWindow()
      const [aqui, todas] = await Promise.all([currentMonitor(), availableMonitors()])
      // the TV: the biggest screen that is not this window's
      const otras = todas.filter((m) => !aqui || m.name !== aqui.name)
      if (!otras.length) return false
      const tele = otras.sort((a, b) => b.size.width * b.size.height - a.size.width * a.size.height)[0]
      const ya = await WebviewWindow.getByLabel(ESCENARIO)
      if (ya) { await ya.setFocus(); return true }
      const w = new WebviewWindow(ESCENARIO, {
        url: `/#${ESCENARIO}`, title: 'Karaoke · El Reproductor', visible: false, decorations: false, focus: true,
        x: tele.position.x / tele.scaleFactor, y: tele.position.y / tele.scaleFactor, width: 1280, height: 720
      })
      await new Promise<void>((ok, mal) => {
        w.once('tauri://created', () => ok())
        w.once('tauri://error', (e) => mal(new Error(String(e.payload))))
      })
      await w.setPosition(new PhysicalPosition(tele.position.x, tele.position.y))
      await w.setFullscreen(true)
      await w.show()
      // the table stays where it was, in front on its screen
      yo.setFocus().catch(() => {})
      return true
    },
    pantallaCompleta: (on) => getCurrentWindow().setFullscreen(on),
    async cerrarse() { if (esEscenario()) await getCurrentWindow().destroy() }
  }
}
