<template>
  <div class="overlay" @mousedown.self="$emit('close')" @keydown.esc="$emit('close')">
    <div class="card dialog picker">
      <header>
        <h2>{{ title }}</h2>
        <p v-if="subtitle">{{ subtitle }}</p>
      </header>
      <div class="body">
        <aside class="places">
          <button v-for="p in places" :key="p.path" class="place" :class="{ on: sameDir(p.path, path) }" @click="go(p.path)">
            <Icon :name="placeIcon[p.kind] || 'folder'" :size="16" />
            <span class="ellipsis">{{ p.name }}</span>
          </button>
        </aside>
        <section class="main">
          <form class="where" @submit.prevent="go(typed)">
            <button type="button" class="icon-btn" title="Subir un nivel" :disabled="!parent" @click="parent && go(parent)"><Icon name="back" :size="16" /></button>
            <input class="input" v-model="typed" spellcheck="false" placeholder="Escribe o pega una ruta y pulsa Enter" />
          </form>
          <div class="list">
            <div v-for="e in entries" :key="e.path" class="row" :class="{ sel: selected.has(e.path), file: !e.is_dir }"
                 @click="click(e)" @dblclick="e.is_dir ? go(e.path) : null">
              <span v-if="mode === 'files'" class="check" :class="{ on: selected.has(e.path) }" @click.stop="toggle(e)"><Icon v-if="selected.has(e.path)" name="check" :size="13" /></span>
              <Icon v-if="e.is_dir" name="folder" :size="18" class="folder" />
              <Icon v-else name="file" :size="18" :style="{ color: fileKind(e.name).color }" />
              <span class="name ellipsis">{{ e.name }}</span>
              <span class="meta muted">{{ e.is_dir ? '' : bytes(e.size) }}</span>
              <Icon v-if="e.is_dir" name="chevron" :size="14" class="faint" />
            </div>
            <p v-if="!loading && !entries.length && !error" class="none muted">{{ mode === 'files' ? 'Carpeta vacía.' : 'No hay carpetas aquí.' }}</p>
            <p v-if="loading && !entries.length" class="none muted">Cargando…</p>
            <p v-if="error" class="none bad">{{ error }}</p>
          </div>
          <form v-if="making" class="new" @submit.prevent="make">
            <input class="input" v-model="newName" placeholder="Nombre de la carpeta nueva" ref="newInput" />
            <button class="btn" :disabled="!newName.trim() || /[\\/:*?&quot;<>|]/.test(newName)">Crear</button>
          </form>
        </section>
      </div>
      <footer>
        <button v-if="mode === 'folder'" type="button" class="btn ghost" style="margin-right:auto" @click="startMaking"><Icon name="folder-plus" /> Nueva carpeta</button>
        <span v-else class="muted count">{{ selected.size ? (selected.size === 1 ? '1 elegido' : `${selected.size} elegidos`) : 'Marca los archivos o carpetas' }}</span>
        <button type="button" class="btn" @click="$emit('close')">Cancelar</button>
        <button v-if="mode === 'folder'" class="btn primary" :disabled="!path || !!error" @click="choose([path])">{{ ok || 'Elegir esta carpeta' }}</button>
        <button v-else class="btn primary" :disabled="!selected.size" @click="choose([...selected])">{{ ok || 'Elegir' }}{{ selected.size > 1 ? ` (${selected.size})` : '' }}</button>
      </footer>
    </div>
  </div>
</template>

<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import Icon from './Icon.vue'
import { linux, sep } from '../lib/platform'
import { api, bytes, errorText, fileKind, type LocalEntry, type Place } from '../lib/api'

/** This PC's files and folders, in the app's look (instead of Windows' dialogs). Remembers where it was left. */
const props = defineProps<{ mode: 'folder' | 'files'; title: string; subtitle?: string; ok?: string; start?: string | null }>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'pick', paths: string[]): void }>()

const LAST = 'archivador.localPicker.last'
const placeIcon: Record<string, string> = {
  home: 'home', desktop: 'pc', documents: 'file', downloads: 'download', pictures: 'image', music: 'music', videos: 'video',
  drive: 'drive', usb: 'drive', network: 'web',
}

const places = ref<Place[]>([])
const path = ref('')
const typed = ref('')
const parent = ref<string | null>(null)
const entries = ref<LocalEntry[]>([])
const selected = ref(new Set<string>())
const loading = ref(false)
const error = ref('')
const making = ref(false)
const newName = ref('')
const newInput = ref<HTMLInputElement | null>(null)

const norm = (p: string) => (linux ? p.replace(/\/+$/, '') : p.replace(/[\\/]+$/, '').toLowerCase())
const sameDir = (a: string, b: string) => norm(a) === norm(b)

async function go(p: string) {
  p = p.trim().replace(/^"|"$/g, '')
  if (!p) return
  if (/^[a-z]:$/i.test(p)) p += '\\'
  loading.value = true
  error.value = ''
  try {
    const l = await api.localList(p, props.mode === 'files')
    path.value = l.path
    typed.value = l.path
    parent.value = l.parent
    entries.value = l.entries
    selected.value = new Set()
    localStorage.setItem(LAST, l.path)
  } catch (e) {
    error.value = errorText(e)
    typed.value = p
  } finally {
    loading.value = false
  }
}

function toggle(e: LocalEntry) {
  const s = new Set(selected.value)
  s.has(e.path) ? s.delete(e.path) : s.add(e.path)
  selected.value = s
}

function click(e: LocalEntry) {
  if (e.is_dir) go(e.path)
  else if (props.mode === 'files') toggle(e)
}

function choose(paths: string[]) {
  emit('pick', paths)
}

async function startMaking() {
  making.value = !making.value
  if (making.value) { await nextTick(); newInput.value?.focus() }
}

async function make() {
  const target = `${path.value}${path.value.endsWith(sep) ? '' : sep}${newName.value.trim()}`
  try {
    await api.localMkdir(target)
    newName.value = ''
    making.value = false
    await go(target)
  } catch (e) {
    error.value = errorText(e)
  }
}

onMounted(async () => {
  places.value = await api.localPlaces()
  const first = props.start || localStorage.getItem(LAST) || places.value.find((p) => p.kind === (props.mode === 'files' ? 'documents' : 'home'))?.path || places.value[0]?.path
  if (first) await go(first)
  // the folder remembered may be gone (a USB disk): then the user's folder
  if (error.value && places.value[0]) await go(places.value[0].path)
})
</script>

<style scoped>
.picker { width: min(820px, 100%); height: min(600px, 100%); }
.picker > .body { flex: 1; overflow: hidden; min-height: 0; display: grid; grid-template-columns: 200px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); gap: 14px; padding-top: 6px; }
.places { display: flex; flex-direction: column; gap: 2px; overflow: auto; border-right: 1px solid var(--line); padding-right: 10px; }
.place { display: flex; align-items: center; gap: 9px; padding: 7px 9px; border: 0; border-radius: 8px; background: transparent; cursor: pointer; color: var(--muted); font-weight: 600; font-size: 13px; text-align: left; }
.place:hover { background: var(--surface-3); color: var(--text); }
.place.on { background: var(--accent-soft); color: var(--accent-text); }
.main { display: flex; flex-direction: column; gap: 10px; min-height: 0; min-width: 0; }
.where { display: flex; gap: 6px; align-items: center; }
.where .input { height: 34px; font-size: 13px; }
.list { flex: 1; overflow: auto; border: 1px solid var(--line); border-radius: 10px; min-height: 0; }
.row { display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-bottom: 1px solid var(--line); cursor: pointer; }
.row:last-child { border-bottom: 0; }
.row:hover { background: var(--surface-2); }
.row.sel { background: var(--accent-soft); }
.name { flex: 1; font-weight: 600; font-size: 13px; }
.meta { font-size: 12px; white-space: nowrap; }
.folder { color: #6366f1; }
.check { width: 18px; height: 18px; border-radius: 5px; border: 1.5px solid var(--faint); display: grid; place-items: center; flex: none; }
.check.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
.none { padding: 16px; margin: 0; }
.bad { color: var(--danger); }
.new { display: flex; gap: 8px; }
.count { margin-right: auto; align-self: center; font-size: 13px; }
</style>
