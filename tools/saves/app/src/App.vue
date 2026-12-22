<template>
  <div v-if="store.ready && !store.installed" class="missing">
    <img src="/mark.svg" alt="" width="64" height="64" />
    <h1>Falta la herramienta de PC Toolkit</h1>
    <p>Partidas enseña lo que guarda la herramienta «Partidas» de PC Toolkit. Instálala desde su panel y vuelve aquí.</p>
    <button class="btn primary" @click="openToolkit().catch((e) => toast(String(e), true))">Abrir PC Toolkit</button>
  </div>
  <template v-else-if="store.ready">
    <Library v-show="!game" @open="(k) => (open = k)" />
    <Game v-if="game" :key="game.Key" :game="game" @close="open = null" />
  </template>
  <div v-if="store.toast" class="toast" :class="{ bad: store.toast.bad }" role="status">{{ store.toast.text }}<button class="icon-btn" aria-label="Cerrar" @click="store.toast = null"><Icon name="x" :size="15" /></button></div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { openToolkit } from './lib/api'
import { start, store, toast } from './lib/store'
import Icon from './components/Icon.vue'
import Game from './views/Game.vue'
import Library from './views/Library.vue'

// #<game> opens it (for screenshots in a browser)
const open = ref<string | null>(decodeURIComponent(location.hash.slice(1)) || null)
const game = computed(() => store.games.find((g) => g.Key === open.value))
onMounted(() => start().catch((e) => toast(String(e), true)))
</script>
