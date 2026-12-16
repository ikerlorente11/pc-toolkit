<template>
  <div class="select-box">
  <button ref="button" type="button" class="input select" :class="{ open }" :disabled="disabled"
          aria-haspopup="listbox" :aria-expanded="open" @click="toggle" @keydown="key">
    <span class="ellipsis">{{ label }}</span>
    <Icon name="chevron" :size="14" class="chev" />
  </button>
  <Teleport to="body">
    <div v-if="open" class="select-catch" @mousedown="close" @wheel.passive="close" />
    <ul v-if="open" ref="list" class="select-menu card" role="listbox" :style="place">
      <li v-for="(o, i) in options" :key="String(o.value)" role="option" :aria-selected="o.value === model"
          :class="{ on: o.value === model, hot: i === hot }" @mousemove="hot = i" @mousedown.prevent="choose(o.value)">
        <span class="ellipsis">{{ o.label }}</span>
        <Icon v-if="o.value === model" name="check" :size="15" class="tick" />
      </li>
    </ul>
  </Teleport>
  </div>
</template>

<script setup lang="ts" generic="T extends string | number">
/**
 * The app's own dropdown, in its look (not Windows' one): a field like the others that opens a list under it.
 * Arrows, Enter and Esc work as in a native one; the list goes to <body>, so a dialog's edges do not cut it.
 */
import { computed, nextTick, ref } from 'vue'
import Icon from './Icon.vue'

const props = defineProps<{ options: { value: T; label: string }[]; disabled?: boolean }>()
const model = defineModel<T>({ required: true })
const emit = defineEmits<{ change: [value: T] }>()

const button = ref<HTMLButtonElement | null>(null)
const list = ref<HTMLUListElement | null>(null)
const open = ref(false)
const hot = ref(0)
const place = ref<Record<string, string>>({})

const label = computed(() => props.options.find((o) => o.value === model.value)?.label ?? '')

async function toggle() {
  if (open.value) { close(); return }
  const r = button.value!.getBoundingClientRect()
  const below = window.innerHeight - r.bottom
  const height = Math.min(props.options.length * 36 + 10, 300)
  place.value = {
    left: `${r.left}px`,
    minWidth: `${r.width}px`,
    ...(below < height + 12 && r.top > below ? { bottom: `${window.innerHeight - r.top + 4}px` } : { top: `${r.bottom + 4}px` }),
  }
  hot.value = Math.max(0, props.options.findIndex((o) => o.value === model.value))
  open.value = true
  await nextTick()
  list.value?.children[hot.value]?.scrollIntoView({ block: 'nearest' })
}

function close() { open.value = false }

function choose(value: T) {
  close()
  button.value?.focus()
  if (value === model.value) return
  model.value = value
  emit('change', value)
}

function key(e: KeyboardEvent) {
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault()
    if (!open.value) { toggle(); return }
    const n = props.options.length
    hot.value = (hot.value + (e.key === 'ArrowDown' ? 1 : n - 1)) % n
    list.value?.children[hot.value]?.scrollIntoView({ block: 'nearest' })
  } else if ((e.key === 'Enter' || e.key === ' ') && open.value) {
    e.preventDefault()
    const o = props.options[hot.value]
    if (o) choose(o.value)
  } else if (e.key === 'Escape' && open.value) {
    e.preventDefault()
    e.stopPropagation()
    close()
  } else if (e.key === 'Tab') close()
}
</script>

<style scoped>
.select-box { display: grid; min-width: 0; }
.select { display: flex; align-items: center; justify-content: space-between; gap: 8px; cursor: pointer; text-align: left; }
.select:disabled { opacity: .5; cursor: default; }
.select.open { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
.chev { transform: rotate(90deg); color: var(--faint); flex: none; transition: transform .12s; }
.select.open .chev { transform: rotate(-90deg); }
</style>

<style>
.select-catch { position: fixed; inset: 0; z-index: 90; }
.select-menu {
  position: fixed; z-index: 91; margin: 0; padding: 5px; list-style: none; max-height: 300px; overflow: auto;
  box-shadow: 0 8px 28px rgba(20, 22, 28, .18);
}
.select-menu li {
  display: flex; align-items: center; justify-content: space-between; gap: 12px; height: 34px; padding: 0 10px;
  border-radius: 7px; cursor: pointer; white-space: nowrap;
}
.select-menu li.hot { background: var(--surface-2); }
.select-menu li.on { color: var(--accent); font-weight: 600; }
.select-menu .tick { flex: none; }
</style>
