<template>
  <section class="cloud">
    <header class="top">
      <div class="spaces">
        <button v-for="s in spaces" :key="s.id" class="space" :class="{ on: s.id === space }" @click="openSpace(s.id)">
          <Icon :name="s.kind === 'personal' ? 'home' : s.kind === 'project' ? 'space' : 'share'" :size="16" />
          {{ s.name }}
        </button>
      </div>
      <div class="nav">
        <nav class="crumbs">
          <button class="crumb" :class="{ last: !crumbs.length }" @click="go('/')">{{ spaceName }}</button>
          <template v-for="(c, i) in crumbs" :key="c.path">
            <Icon name="chevron" :size="14" class="faint" />
            <button class="crumb" :class="{ last: i === crumbs.length - 1 }" @click="go(c.path)">{{ c.name }}</button>
          </template>
        </nav>
        <span v-if="pairHere" class="pill ok"><Icon name="sync" :size="13" /> Sincronizada con {{ pairHere.local }}</span>
        <input class="input filter" v-model="filter" placeholder="Filtrar esta carpeta" />
        <button class="icon-btn" title="Actualizar" @click="go(path)"><Icon name="refresh" /></button>
      </div>
      <div class="toolbar">
        <template v-if="!selected.length">
          <button class="btn primary" @click="pickFiles"><Icon name="upload" /> Subir archivos</button>
          <button class="btn" @click="pickFolder"><Icon name="folder-up" /> Subir carpeta</button>
          <button class="btn" @click="naming = { mode: 'new', value: '' }"><Icon name="folder-plus" /> Nueva carpeta</button>
          <button v-if="!pairHere" class="btn ghost" @click="$emit('sync-here', { space, spaceName, path })"><Icon name="sync" /> Sincronizar esta carpeta…</button>
        </template>
        <template v-else>
          <span class="count">{{ selected.length === 1 ? '1 elemento' : `${selected.length} elementos` }}</span>
          <button class="btn primary" @click="download(false)"><Icon name="download" /> Descargar</button>
          <button class="btn" @click="download(true)">Descargar en…</button>
          <button v-if="selected.length === 1" class="btn" @click="makeLink"><Icon name="link" /> Enlace público</button>
          <button v-if="selected.length === 1" class="icon-btn" title="Renombrar" @click="naming = { mode: 'rename', value: selected[0].name }"><Icon name="pencil" /></button>
          <button v-if="selected.length === 1 && selected[0].is_dir" class="icon-btn" title="Cambiar icono" @click="changeIcon"><Icon name="palette" /></button>
          <button v-if="selected.length === 1" class="icon-btn" title="Ver en la web" @click="openWeb"><Icon name="web" /></button>
          <button class="icon-btn bad" title="Borrar" @click="remove"><Icon name="trash" /></button>
          <button class="icon-btn" title="Quitar la selección" @click="selected = []"><Icon name="x" /></button>
        </template>
      </div>
    </header>

    <div class="list card" @click.self="selected = []">
      <div class="head">
        <span></span><span>Nombre</span><span>Tamaño</span><span>Modificado</span>
      </div>
      <div class="rows" @click.self="selected = []">
        <button v-for="(e, i) in shown" :key="e.path" class="row" :class="{ sel: isSel(e) }"
                @click="click(e, i, $event)" @dblclick="open(e)">
          <span class="ico">
            <svg v-if="e.is_dir && folderIcon(e.icon)" class="custom" width="20" height="20" viewBox="0 0 24 24" fill="none"
                 stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
                 :style="{ color: folderIcon(e.icon)!.color, background: tint(folderIcon(e.icon)!.color) }" v-html="folderIcon(e.icon)!.paths" />
            <Icon v-else-if="e.is_dir" name="folder" :size="20" class="folder" />
            <Icon v-else name="file" :size="20" :style="{ color: fileKind(e.name).color }" />
          </span>
          <span class="name ellipsis">
            {{ e.name }}
            <span v-if="e.is_dir && pairOf(e.path)" class="pill ok tiny" :title="pairOf(e.path)!.local"><Icon name="sync" :size="12" /></span>
          </span>
          <span class="muted">{{ e.is_dir ? (e.size ? bytes(e.size) : '—') : bytes(e.size) }}</span>
          <span class="muted">{{ when(e.mtime) }}</span>
        </button>
        <div v-if="!loading && !shown.length && !error" class="empty">
          <Icon name="upload" :size="32" class="faint" />
          <h3>{{ filter ? 'Nada coincide' : 'Carpeta vacía' }}</h3>
          <p v-if="!filter">Arrastra aquí archivos o carpetas {{ linux ? '' : 'del Explorador ' }}para subirlos.</p>
        </div>
        <div v-if="loading && !entries.length" class="empty"><p>Cargando…</p></div>
        <div v-if="error" class="empty">
          <Icon name="warning" :size="28" />
          <p>{{ error }}</p>
          <button class="btn" @click="go(path)">Reintentar</button>
        </div>
      </div>
    </div>

    <div v-if="naming" class="overlay" @mousedown.self="naming = null">
      <form class="card dialog small" @submit.prevent="applyName">
        <header><h2>{{ naming.mode === 'new' ? 'Nueva carpeta' : 'Renombrar' }}</h2></header>
        <div class="body"><input class="input" v-model="naming.value" autofocus @focus="($event.target as HTMLInputElement).select()" /></div>
        <footer>
          <button type="button" class="btn" @click="naming = null">Cancelar</button>
          <button class="btn primary" :disabled="!naming.value.trim() || /[\\/]/.test(naming.value)">{{ naming.mode === 'new' ? 'Crear' : 'Renombrar' }}</button>
        </footer>
      </form>
    </div>

    <div v-if="link" class="overlay" @mousedown.self="link = null">
      <div class="card dialog small">
        <header>
          <h2>Enlace público</h2>
          <p>Cualquiera con el enlace y la contraseña puede ver y descargar «{{ link.name }}». Se quita desde la web, en Compartir.</p>
        </header>
        <div class="body">
          <p v-if="link.busy" class="muted">Creando el enlace…</p>
          <template v-else>
            <label class="field"><span>Enlace</span><input class="input" :value="link.url" readonly @focus="($event.target as HTMLInputElement).select()" /></label>
            <label class="field"><span>Contraseña</span><input class="input mono" :value="link.password" readonly @focus="($event.target as HTMLInputElement).select()" /></label>
          </template>
        </div>
        <footer>
          <button class="btn" @click="link = null">Cerrar</button>
          <button class="btn primary" :disabled="link.busy" @click="copyLink">Copiar enlace y contraseña</button>
        </footer>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { confirm, pickIcon, pickLocal } from '../lib/dialogs'
import { folderIcon, tint } from '../lib/folderIcons'
import { openUrl } from '@tauri-apps/plugin-opener'
import Icon from '../components/Icon.vue'
import { linux } from '../lib/platform'
import { api, baseName, bytes, errorText, fileKind, joinPath, parentPath, when, type Entry, type Space } from '../lib/api'
import { store, toast } from '../lib/store'

defineEmits<{ (e: 'sync-here', v: { space: string; spaceName: string; path: string }): void }>()

const spaces = ref<Space[]>([])
const space = ref('')
const path = ref('/')
const entries = ref<Entry[]>([])
const folderEntry = ref<Entry | null>(null)
const loading = ref(false)
const error = ref('')
const filter = ref('')
const selected = ref<Entry[]>([])
const anchor = ref(-1)
const naming = ref<{ mode: 'new' | 'rename'; value: string } | null>(null)
const link = ref<{ name: string; url: string; password: string; busy: boolean } | null>(null)

const spaceName = computed(() => spaces.value.find((s) => s.id === space.value)?.name || 'El Archivador')
const crumbs = computed(() => {
  const parts = path.value.split('/').filter(Boolean)
  return parts.map((name, i) => ({ name, path: '/' + parts.slice(0, i + 1).join('/') }))
})
const shown = computed(() => {
  const f = filter.value.trim().toLowerCase()
  return f ? entries.value.filter((e) => e.name.toLowerCase().includes(f)) : entries.value
})
const pairOf = (p: string) => store.pairs.find((x) => x.space === space.value && x.remote === p)
const pairHere = computed(() => pairOf(path.value))

/** Where uploads dropped on the window go (App.vue). */
defineExpose({ where: () => ({ space: space.value, spaceName: spaceName.value, path: path.value }), refresh: () => go(path.value) })

async function go(p: string) {
  path.value = p
  selected.value = []
  loading.value = true
  error.value = ''
  try {
    const l = await api.list(space.value, p)
    entries.value = l.entries
    folderEntry.value = l.folder
  } catch (e) {
    error.value = errorText(e)
    entries.value = []
  } finally {
    loading.value = false
  }
}

function openSpace(id: string) {
  space.value = id
  filter.value = ''
  go('/')
}

const isSel = (e: Entry) => selected.value.some((s) => s.path === e.path)

function click(e: Entry, i: number, ev: MouseEvent) {
  if (ev.shiftKey && anchor.value >= 0) {
    const [a, b] = [Math.min(anchor.value, i), Math.max(anchor.value, i)]
    selected.value = shown.value.slice(a, b + 1)
    return
  }
  if (ev.ctrlKey) {
    selected.value = isSel(e) ? selected.value.filter((s) => s.path !== e.path) : [...selected.value, e]
  } else {
    selected.value = [e]
  }
  anchor.value = i
}

function open(e: Entry) {
  if (e.is_dir) {
    filter.value = ''
    go(e.path)
  } else {
    selected.value = [e]
    download(false)
  }
}

async function pickFiles() {
  const files = await pickLocal({ mode: 'files', title: 'Subir a El Archivador', subtitle: 'Marca los archivos y carpetas que quieras subir aquí.', ok: 'Subir' })
  if (files && files.length) upload(files)
}

async function pickFolder() {
  const dir = await pickLocal({ mode: 'folder', title: 'Subir una carpeta a El Archivador', subtitle: 'Entra en la carpeta que quieres subir.', ok: 'Subir esta carpeta' })
  if (dir) upload(dir)
}

async function upload(paths: string[]) {
  await api.upload(paths, space.value, path.value)
  toast(paths.length === 1 ? `Subiendo ${baseName(paths[0])}…` : `Subiendo ${paths.length} elementos…`)
}

async function download(choose: boolean) {
  let dest = await api.downloadsDir()
  if (choose) {
    const dir = await pickLocal({ mode: 'folder', title: 'Descargar en…', subtitle: 'La carpeta de este PC donde se guarda.', ok: 'Descargar aquí', start: dest })
    if (!dir) return
    dest = dir[0]
  }
  await api.download(selected.value, space.value, dest)
  toast(`Bajando a ${dest}`)
  selected.value = []
}

async function applyName() {
  if (!naming.value) return
  const name = naming.value.value.trim()
  try {
    if (naming.value.mode === 'new') {
      await api.mkdir(space.value, joinPath(path.value, name))
    } else {
      const e = selected.value[0]
      await api.rename(space.value, e.path, joinPath(parentPath(e.path), name))
    }
    naming.value = null
    await go(path.value)
  } catch (e) {
    toast(errorText(e), true)
  }
}

/** The folder's icon: kept on the folder in the cloud, so the web, the phone and other PCs show it too. */
async function changeIcon() {
  const e = selected.value[0]
  const id = await pickIcon({ title: `Icono de «${e.name}»`, current: e.icon })
  if (id === null || id === (e.icon || '')) return
  try {
    await api.setIcon(space.value, e.path, id)
    entries.value = entries.value.map((x) => (x.path === e.path ? { ...x, icon: id } : x))
    selected.value = selected.value.map((x) => (x.path === e.path ? { ...x, icon: id } : x))
  } catch (err) {
    toast(errorText(err), true)
  }
}

async function makeLink() {
  const e = selected.value[0]
  link.value = { name: e.name, url: '', password: '', busy: true }
  try {
    const made = await api.link(space.value, e.fileid)
    link.value = { name: e.name, ...made, busy: false }
  } catch (err) {
    link.value = null
    toast(errorText(err), true)
  }
}

async function copyLink() {
  if (!link.value) return
  await navigator.clipboard.writeText(`${link.value.url}\nContraseña: ${link.value.password}`)
  link.value = null
  toast('Enlace y contraseña copiados')
}

async function openWeb() {
  const url = await api.webUrl(selected.value[0].fileid)
  if (url) openUrl(url)
}

async function remove() {
  const n = selected.value.length
  const what = n === 1 ? `«${selected.value[0].name}»` : `${n} elementos`
  const ok = await confirm({ title: `¿Borrar ${what}?`, text: `Se mueve${n === 1 ? '' : 'n'} a la papelera de El Archivador; se puede recuperar desde la web.`, ok: 'Borrar', danger: true })
  if (!ok) return
  try {
    await api.remove(space.value, selected.value.map((e) => e.path))
    await go(path.value)
  } catch (e) {
    toast(errorText(e), true)
  }
}

// a folder's uploads finished: what is there now
watch(() => store.transfers.uploads, (n, before) => {
  if (n < before && space.value) go(path.value)
})

onMounted(async () => {
  try {
    spaces.value = await api.spaces()
    space.value = spaces.value[0]?.id || ''
    if (space.value) await go('/')
  } catch (e) {
    error.value = errorText(e)
  }
})
</script>

<style scoped>
.cloud { height: 100%; display: flex; flex-direction: column; gap: 12px; padding: 18px 22px 18px; min-height: 0; }
.top { display: grid; gap: 12px; }
.spaces { display: flex; gap: 6px; flex-wrap: wrap; }
.space { display: inline-flex; align-items: center; gap: 7px; border: 1px solid var(--line); background: var(--surface); border-radius: 999px; padding: 6px 13px; cursor: pointer; font-weight: 600; color: var(--muted); }
.space.on { background: var(--accent-soft); border-color: transparent; color: var(--accent-text); }
.nav { display: flex; align-items: center; gap: 10px; min-height: 34px; }
.crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; flex: 1; min-width: 0; }
.crumb { border: 0; background: transparent; padding: 4px 6px; border-radius: 6px; cursor: pointer; color: var(--muted); font-weight: 700; font-size: 16px; }
.crumb:hover { background: var(--surface-3); color: var(--text); }
.crumb.last { color: var(--text); }
.filter { width: 200px; height: 32px; }
.toolbar { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; min-height: 34px; }
.count { font-weight: 700; margin-right: 4px; }
.list { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.head, .row { display: grid; grid-template-columns: 40px minmax(0, 1fr) 110px 150px; align-items: center; }
.head { padding: 9px 10px; border-bottom: 1px solid var(--line); font-size: 12px; font-weight: 700; color: var(--faint); text-transform: uppercase; letter-spacing: .04em; }
.rows { flex: 1; overflow: auto; }
.row { width: 100%; padding: 8px 10px; border: 0; border-bottom: 1px solid var(--line); background: transparent; text-align: left; cursor: default; }
.row:hover { background: var(--surface-2); }
.row.sel { background: var(--accent-soft); }
.ico { display: grid; place-items: center; }
.custom { border-radius: 5px; padding: 1px; box-sizing: content-box; margin: -1px; }
.folder { color: #6366f1; fill: color-mix(in srgb, #6366f1 18%, transparent); }
.name { font-weight: 600; display: flex; align-items: center; gap: 8px; }
.tiny { padding: 2px 5px; }
.dialog.small { width: min(460px, 100%); }
.icon-btn.bad:hover { color: var(--danger); background: var(--danger-soft); }
.mono { font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace; letter-spacing: .04em; }
</style>
