<template>
  <div class="rp rd-escenario">
    <EscenarioView :escenario="escenario" />
  </div>
</template>

<script setup lang="ts">
import { onMounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { EscenarioView, Escenario, KaraokeProcesado, Mesa } from 'reproductor-player'
import 'reproductor-player/ui.css'
import { desktopKaraoke, desktopPantallas } from './lib/karaoke'

/**
 * The karaoke's stage in a window of its own, at full screen on the TV (the app's window, the table, stays on the PC's
 * screen). The same table as the app's (this PC's storage, both windows follow each other's changes); the queue is
 * prepared from the app's window, this one only sings it. It obeys the table's remote control through Tauri's events.
 */
const mesa = new Mesa(new KaraokeProcesado(desktopKaraoke()), { url: async () => '', alimentar: false })
const escenario = new Escenario(mesa, desktopPantallas(), { ventana: true })

onMounted(() => {
  escenario.empezar()
  // closed from the keyboard (Alt+F4): it leaves as from its button (a song halfway, cancelled; the table told)
  getCurrentWindow().onCloseRequested(async (e) => {
    e.preventDefault()
    await escenario.salir()
  }).catch(() => {})
})
</script>

<style>
html, body { margin: 0; background: #0d0820; overflow: hidden; }
</style>
