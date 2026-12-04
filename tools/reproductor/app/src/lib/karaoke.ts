/** The karaoke's heavy work as the Rust side does it (src-tauri/src/karaoke.rs): the karaoke pack, downloaded apart the
 *  first time, separates each song of the queue and measures its melody; what it leaves is served by `media` (k/…). */
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { CancionKaraoke, KaraokeBackend, KaraokeStatus, MetaCancion, Pedido, Trabajo } from 'reproductor-player'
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
    setLimite: (bytes: number | null) => invoke('karaoke_cache_limite', { bytes }),
    vaciar: () => invoke('karaoke_cache_vaciar')
  }
}
