<template>
  <div class="tree">
    <div class="rows">
      <p v-if="!space" class="muted none">Elige primero la carpeta del Archivador.</p>
      <template v-else>
        <div v-for="r in rows" :key="r.rel" class="row" :style="{ paddingLeft: `${8 + r.depth * 20}px` }">
          <button type="button" class="twist" :class="{ open: expanded.has(r.rel) }" :disabled="r.state === 'parent'" :title="expanded.has(r.rel) ? 'Plegar' : 'Desplegar'" @click="toggleOpen(r.rel)">
            <Icon name="chevron" :size="14" />
          </button>
          <label class="check" :class="{ off: r.state !== 'in', inherited: r.state === 'parent' }">
            <input type="checkbox" :checked="r.state === 'in'" :disabled="r.state === 'parent'" @change="setIn(r.rel, ($event.target as HTMLInputElement).checked)" />
            <Icon name="folder" class="folder" :size="16" />
            <span class="ellipsis">{{ r.name }}</span>
          </label>
        </div>
        <p v-if="state('') === 'loading'" class="muted none">Cargando…</p>
        <p v-else-if="state('') === 'empty'" class="muted none">No hay carpetas: se sincroniza todo.</p>
        <p v-if="error" class="error">{{ error }}</p>
      </template>
    </div>
    <small class="muted">{{ summary }}</small>
  </div>
</template>

<script setup lang="ts">
// The cloud's folders of a pair, to untick the ones that are not synced. An unticked folder is written as a path
// from the pair's root («/Lectura», «/Salud/Pruebas»): it and all it holds stay out, on both sides. What is inside
// an unticked folder is out too (its box is greyed). Other rules (wildcards, bare names) also untick what they match;
// ticking such a folder again removes the rule that left it out.
import { computed, reactive, ref, watch } from 'vue'
import Icon from './Icon.vue'
import { api, errorText, joinPath, type Entry } from '../lib/api'

const props = defineProps<{ space: string; root: string; modelValue: string[] }>()
const emit = defineEmits<{ (e: 'update:modelValue', v: string[]): void }>()

const children = reactive(new Map<string, Entry[] | 'loading'>())
const expanded = reactive(new Set<string>())
const error = ref('')

const lower = (s: string) => s.toLowerCase()
const clean = (p: string) => p.trim().replace(/\\/g, '/').replace(/^\/+|\/+$/g, '')
const anchored = computed(() => props.modelValue.filter((p) => p.trim().startsWith('/')).map((p) => lower(clean(p))).filter(Boolean))
const patterns = computed(() => props.modelValue.filter((p) => !p.trim().startsWith('/')).map(clean).filter(Boolean))

function glob(pattern: string, text: string) {
  const re = pattern.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.')
  return new RegExp(`^${re}$`, 'i').test(text)
}

/** Left out by its own rule (not by a folder above it). */
function outByItself(rel: string) {
  const name = rel.split('/').pop() || rel
  return anchored.value.includes(lower(rel)) || patterns.value.some((p) => (p.includes('/') ? glob(p, rel) : glob(p, name)))
}

function outByParent(rel: string) {
  const parts = rel.split('/')
  for (let i = 1; i < parts.length; i++) if (outByItself(parts.slice(0, i).join('/'))) return true
  return false
}

function state(rel: string): 'loading' | 'empty' | 'ready' {
  const c = children.get(rel)
  if (c === undefined || c === 'loading') return 'loading'
  return c.length ? 'ready' : 'empty'
}

interface Row { rel: string; name: string; depth: number; state: 'in' | 'out' | 'parent' }
const rows = computed(() => {
  const out: Row[] = []
  const walk = (rel: string, depth: number) => {
    const c = children.get(rel)
    if (!Array.isArray(c)) return
    for (const e of c) {
      const r = rel ? `${rel}/${e.name}` : e.name
      out.push({ rel: r, name: e.name, depth, state: outByParent(r) ? 'parent' : outByItself(r) ? 'out' : 'in' })
      if (expanded.has(r)) walk(r, depth + 1)
    }
  }
  walk('', 0)
  return out
})

const summary = computed(() => {
  const n = props.modelValue.length
  if (!n) return 'Se sincroniza todo. Quita la marca de las carpetas que no quieras en este PC.'
  const names = props.modelValue.map((p) => clean(p)).join(', ')
  return `Fuera: ${names}.`
})

async function load(rel: string) {
  if (children.has(rel)) return
  children.set(rel, 'loading')
  try {
    const at = rel ? joinPath(props.root || '/', rel) : props.root || '/'
    const list = (await api.list(props.space, at)).entries.filter((e) => e.is_dir).sort((a, b) => a.name.localeCompare(b.name, 'es', { sensitivity: 'base' }))
    children.set(rel, list)
  } catch (e) {
    children.delete(rel)
    error.value = errorText(e)
  }
}

function toggleOpen(rel: string) {
  if (expanded.has(rel)) expanded.delete(rel)
  else {
    expanded.add(rel)
    load(rel)
  }
}

function setIn(rel: string, on: boolean) {
  const key = lower(rel)
  // what was already left out inside it is covered by the folder itself
  let next = props.modelValue.filter((p) => {
    const c = lower(clean(p))
    return !(p.trim().startsWith('/') && (c === key || c.startsWith(`${key}/`)))
  })
  if (on) {
    const name = rel.split('/').pop() || rel
    next = next.filter((p) => p.trim().startsWith('/') || !(clean(p).includes('/') ? glob(clean(p), rel) : glob(clean(p), name)))
  } else {
    next.push(`/${rel}`)
  }
  emit('update:modelValue', next)
}

watch(
  () => [props.space, props.root],
  () => {
    children.clear()
    expanded.clear()
    error.value = ''
    if (props.space) load('')
  },
  { immediate: true },
)
</script>

<style scoped>
.tree { display: grid; gap: 6px; }
.rows { border: 1px solid var(--line); border-radius: 10px; overflow: auto; max-height: 260px; min-height: 120px; padding: 4px 0; }
.row { display: flex; align-items: center; gap: 4px; padding-right: 10px; }
.row:hover { background: var(--surface-2); }
.twist { border: 0; background: transparent; width: 24px; height: 28px; display: grid; place-items: center; cursor: pointer; color: var(--muted); border-radius: 6px; flex: none; }
.twist:hover:not(:disabled) { background: var(--surface-3); color: var(--text); }
.twist:disabled { opacity: 0.35; cursor: default; }
.twist :deep(svg) { transition: transform 0.12s; }
.twist.open :deep(svg) { transform: rotate(90deg); }
.check { display: flex; align-items: center; gap: 8px; min-width: 0; flex: 1; padding: 5px 0; cursor: pointer; }
.check input { margin: 0; accent-color: var(--accent); flex: none; }
.check.off span { color: var(--muted); text-decoration: line-through; }
.check.inherited { cursor: default; opacity: 0.6; }
.folder { color: #6366f1; flex: none; }
.check.off .folder { color: var(--muted); }
.none { padding: 12px; margin: 0; }
.error { color: var(--danger); padding: 8px 12px; margin: 0; }
</style>
