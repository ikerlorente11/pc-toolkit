<template>
  <div v-if="ready" class="up-banner card" role="status">
    <span><strong>El Archivador {{ ready }}</strong> está lista. Se instalará al cerrar la app.</span>
    <button class="btn primary small" :disabled="busy" @click="now">Reiniciar ahora</button>
    <button class="icon-btn" title="Más tarde" aria-label="Más tarde" @click="ready = ''">✕</button>
  </div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

/**
 * The app updating itself, with PC Toolkit or without it (src-tauri/src/updater.rs): a minute after opening and every six
 * hours it looks for a newer release and downloads it; then this says so, and it installs on «Reiniciar ahora» or
 * when the app closes. As in La Estantería and El Reproductor.
 */
const ready = ref('')
const busy = ref(false)
let timer: any = null
async function check() {
  try {
    const s = await invoke<{ managed: boolean; ready: string | null }>('update_check')
    if (s.ready) ready.value = s.ready
  } catch (_) { /* offline, or GitHub not answering: next time */ }
}
async function now() {
  busy.value = true
  try { await invoke('update_install') } catch (_) { busy.value = false }
}
onMounted(() => {
  timer = setTimeout(function again() { check(); timer = setTimeout(again, 6 * 3600 * 1000) }, 60 * 1000)
})
onBeforeUnmount(() => clearTimeout(timer))
</script>

<style scoped>
.up-banner { position: fixed; right: 16px; bottom: 16px; z-index: 80; display: flex; align-items: center; gap: 12px; max-width: min(560px, calc(100vw - 32px)); padding: 10px 10px 10px 16px; }
</style>
