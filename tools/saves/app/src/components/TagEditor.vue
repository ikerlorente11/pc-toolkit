<template>
  <div class="tags">
    <button v-for="t in all" :key="t" type="button" class="tag pick" :class="{ on: modelValue.includes(t) }" :style="tagStyle(t)"
            :aria-pressed="modelValue.includes(t)" @click="toggle(t)">{{ t }}</button>
    <input v-model="text" class="new" placeholder="Otra…" aria-label="Etiqueta nueva" maxlength="30" @keydown.enter.prevent="add" @blur="add" />
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { TAGS, tagStyle } from '../lib/format'
import { store } from '../lib/store'

const props = defineProps<{ modelValue: string[] }>()
const emit = defineEmits<{ 'update:modelValue': [string[]] }>()
const text = ref('')
/** the usual ones, and any other already used in some game */
const all = computed(() => [...new Set([...Object.keys(TAGS), ...store.games.flatMap((g) => g.Tags), ...props.modelValue])])
const toggle = (t: string) => emit('update:modelValue', props.modelValue.includes(t) ? props.modelValue.filter((x) => x !== t) : [...props.modelValue, t])
function add() {
  const t = text.value.trim()
  text.value = ''
  if (t && !props.modelValue.includes(t)) emit('update:modelValue', [...props.modelValue, t])
}
</script>

<style scoped>
.tags { display: flex; flex-wrap: wrap; gap: 6px; }
.new { width: 74px; height: 26px; border: 1px dashed var(--line); border-radius: 99px; background: none; color: var(--text); font: inherit; font-size: 12px; padding: 0 10px; outline-offset: 1px; }
</style>
