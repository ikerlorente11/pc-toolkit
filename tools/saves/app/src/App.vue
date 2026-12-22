<template>
  <template v-if="store.ready">
    <Library v-show="!game && !settings" @open="(k) => (open = k)" @settings="settings = true" />
    <Settings v-if="settings" @close="settings = false" />
    <Game v-else-if="game" :key="game.Key" :game="game" @close="open = null" />
  </template>
  <div v-if="store.update" class="toast" role="status">
    Partidas {{ store.update }} está lista. Se instalará al salir.
    <button class="btn small" @click="restart">Reiniciar ahora</button>
    <button class="icon-btn" aria-label="Más tarde" @click="store.update = null"><Icon name="x" :size="15" /></button>
  </div>
  <div v-if="store.toast" class="toast" :class="{ bad: store.toast.bad }" role="status">{{ store.toast.text }}<button class="icon-btn" aria-label="Cerrar" @click="store.toast = null"><Icon name="x" :size="15" /></button></div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { installUpdate } from './lib/api'
import { start, store, toast } from './lib/store'
import Icon from './components/Icon.vue'
import Game from './views/Game.vue'
import Library from './views/Library.vue'
import Settings from './views/Settings.vue'

// #<game> opens it, #ajustes the settings (for screenshots in a browser)
const hash = decodeURIComponent(location.hash.slice(1))
const settings = ref(hash === 'ajustes')
const open = ref<string | null>(hash || null)
const game = computed(() => store.games.find((g) => g.Key === open.value))
const restart = () => installUpdate().catch((e) => toast(String(e), true))
onMounted(() => start().catch((e) => toast(String(e), true)))
</script>
