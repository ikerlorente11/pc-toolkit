<template>
  <div class="cover">
    <img v-if="src" :src="src" alt="" draggable="false" @error="broken = src" />
    <div v-else class="none" :style="{ '--h': hue }"><Icon name="pad" :size="26" /><span>{{ game.Name }}</span></div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Game } from '../lib/api'
import { store } from '../lib/store'
import Icon from './Icon.vue'

const props = defineProps<{ game: Game }>()
const broken = ref<string | null>(null)
const src = computed(() => { const s = store.covers[props.game.History]; return s && s !== broken.value ? s : null })
/** a colour of its own for each platform */
const hue = computed(() => [...props.game.Platform].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7))
</script>

<style scoped>
.cover { aspect-ratio: 2 / 3; border-radius: 10px; overflow: hidden; background: var(--surface-3); }
img { width: 100%; height: 100%; object-fit: cover; display: block; }
.none { height: 100%; display: flex; flex-direction: column; justify-content: space-between; padding: 12px; background: hsl(var(--h) 32% 30%); color: #fff; }
.none .icon { opacity: .55; }
.none span { font-weight: 700; font-size: 14px; line-height: 1.25; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 5; -webkit-box-orient: vertical; overflow: hidden; }
</style>
