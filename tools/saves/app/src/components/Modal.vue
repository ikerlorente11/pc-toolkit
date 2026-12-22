<template>
  <div class="veil" @mousedown.self="emit('close')" @keydown.esc="emit('close')">
    <form ref="box" class="modal" role="dialog" aria-modal="true" :aria-label="title" @submit.prevent="emit('ok')">
      <h2>{{ title }}</h2>
      <slot />
      <footer>
        <button type="button" class="btn ghost" @click="emit('close')">Cancelar</button>
        <button class="btn primary">{{ ok }}</button>
      </footer>
    </form>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue'
defineProps<{ title: string; ok: string }>()
const emit = defineEmits<{ close: []; ok: [] }>()
const box = ref<HTMLFormElement>()
onMounted(() => (box.value?.querySelector<HTMLElement>('input') ?? box.value?.querySelector<HTMLElement>('.primary'))?.focus())
</script>
