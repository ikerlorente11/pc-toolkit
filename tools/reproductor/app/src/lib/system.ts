import { invoke } from '@tauri-apps/api/core'
import { setSystem } from 'reproductor-player'

/** What the shared app hands out of itself, on the desktop: «Guardar imagen…» (the year's summary) opens the system's
 *  «Guardar como…», in Pictures; sharing, as the web view can (else it is saved so too). */
export function desktopSystem() {
  setSystem({
    async save(files) {
      for (const f of files) {
        const kept = await invoke<boolean>('save_picture', new Uint8Array(await f.blob.arrayBuffer()), { headers: { name: f.name } })
        if (!kept) return false
      }
      return true
    },
    saving: { label: 'Guardar imagen…', done: 'Imagen guardada.' }
  })
}
