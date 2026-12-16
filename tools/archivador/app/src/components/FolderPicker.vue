<template>
  <div class="overlay" @mousedown.self="$emit('close')">
    <div class="card dialog picker">
      <header>
        <h2>{{ title }}</h2>
        <p v-if="subtitle">{{ subtitle }}</p>
      </header>
      <div class="body">
        <div class="where">
          <Select class="space" v-model="space" :options="spaceOptions" @change="go('/')" />
          <nav class="crumbs">
            <button class="crumb" @click="go('/')">{{ spaceName }}</button>
            <template v-for="(c, i) in crumbs" :key="c.path">
              <Icon name="chevron" :size="14" class="faint" />
              <button class="crumb" :class="{ last: i === crumbs.length - 1 }" @click="go(c.path)">{{ c.name }}</button>
            </template>
          </nav>
        </div>
        <div class="list">
          <button v-if="path !== '/'" class="row" @click="go(parentPath(path))">
            <Icon name="back" /> <span class="muted">Subir un nivel</span>
          </button>
          <button v-for="f in folders" :key="f.path" class="row" @click="go(f.path)">
            <svg v-if="folderIcon(f.icon)" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"
                 stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" :style="{ color: folderIcon(f.icon)!.color, flex: 'none' }"
                 v-html="folderIcon(f.icon)!.paths" />
            <Icon v-else name="folder" class="folder" /> <span class="ellipsis">{{ f.name }}</span>
          </button>
          <p v-if="!loading && !folders.length" class="muted none">No hay carpetas aquí.</p>
          <p v-if="loading" class="muted none">Cargando…</p>
          <p v-if="error" class="error">{{ error }}</p>
        </div>
        <form v-if="making" class="new" @submit.prevent="make">
          <input class="input" v-model="newName" placeholder="Nombre de la carpeta nueva" autofocus />
          <button class="btn" :disabled="!newName.trim()">Crear</button>
        </form>
      </div>
      <footer>
        <button class="btn ghost" style="margin-right:auto" @click="making = !making"><Icon name="folder-plus" /> Nueva carpeta</button>
        <button class="btn" @click="$emit('close')">Cancelar</button>
        <button class="btn primary" :disabled="!space" @click="$emit('pick', { space, spaceName, path })">{{ confirm }}</button>
      </footer>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import Icon from './Icon.vue'
import Select from './Select.vue'
import { folderIcon } from '../lib/folderIcons'
import { api, errorText, joinPath, parentPath, type Entry, type Space } from '../lib/api'

const props = withDefaults(defineProps<{ title: string; subtitle?: string; confirm?: string; startSpace?: string; startPath?: string }>(), { confirm: 'Elegir esta carpeta' })
defineEmits<{ (e: 'close'): void; (e: 'pick', v: { space: string; spaceName: string; path: string }): void }>()

const spaces = ref<Space[]>([])
const space = ref('')
const spaceOptions = computed(() => spaces.value.map((s) => ({ value: s.id, label: s.name })))
const path = ref('/')
const folders = ref<Entry[]>([])
const loading = ref(false)
const error = ref('')
const making = ref(false)
const newName = ref('')

const spaceName = computed(() => spaces.value.find((s) => s.id === space.value)?.name || '')
const crumbs = computed(() => {
  const parts = path.value.split('/').filter(Boolean)
  return parts.map((name, i) => ({ name, path: '/' + parts.slice(0, i + 1).join('/') }))
})

async function go(p: string) {
  path.value = p
  loading.value = true
  error.value = ''
  try {
    folders.value = (await api.list(space.value, p)).entries.filter((e) => e.is_dir)
  } catch (e) {
    error.value = errorText(e)
    folders.value = []
  } finally {
    loading.value = false
  }
}

async function make() {
  const target = joinPath(path.value, newName.value.trim())
  try {
    await api.mkdir(space.value, target)
    newName.value = ''
    making.value = false
    await go(target)
  } catch (e) {
    error.value = errorText(e)
  }
}

onMounted(async () => {
  try {
    spaces.value = await api.spaces()
    space.value = props.startSpace || spaces.value[0]?.id || ''
    await go(props.startPath || '/')
  } catch (e) {
    error.value = errorText(e)
  }
})
</script>

<style scoped>
.picker { width: min(600px, 100%); height: min(620px, 100%); }
.body { flex: 1; min-height: 0; grid-template-rows: auto 1fr auto; }
.where { display: grid; gap: 10px; }
.space { width: auto; justify-self: start; min-width: 200px; }
.crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; }
.crumb { border: 0; background: transparent; padding: 4px 6px; border-radius: 6px; cursor: pointer; color: var(--muted); font-weight: 600; }
.crumb:hover { background: var(--surface-3); color: var(--text); }
.crumb.last { color: var(--text); }
.list { border: 1px solid var(--line); border-radius: 10px; overflow: auto; min-height: 160px; }
.row { display: flex; align-items: center; gap: 10px; width: 100%; padding: 9px 12px; border: 0; border-bottom: 1px solid var(--line); background: transparent; cursor: pointer; text-align: left; }
.row:hover { background: var(--surface-2); }
.row:last-child { border-bottom: 0; }
.folder { color: #6366f1; }
.none { padding: 16px; margin: 0; }
.error { color: var(--danger); padding: 12px; margin: 0; }
.new { display: flex; gap: 8px; }
</style>
