<template>
  <section class="sync">
    <header class="top">
      <div>
        <h1>Carpetas sincronizadas</h1>
        <p class="muted">Cada carpeta de este PC se mantiene igual que su carpeta del Archivador, en todos tus dispositivos.</p>
      </div>
      <button class="btn primary" @click="startWizard()"><Icon name="plus" /> Sincronizar una carpeta</button>
    </header>

    <div v-if="!store.pairs.length" class="card empty">
      <Icon name="sync" :size="34" class="faint" />
      <h3>Ninguna carpeta sincronizada todavía</h3>
      <p>Elige una carpeta de este PC y una del Archivador: lo que cambies en una aparece en la otra, y en tus otros PC con la misma pareja.</p>
      <button class="btn primary" @click="startWizard()"><Icon name="plus" /> Sincronizar una carpeta</button>
    </div>

    <div class="pairs">
      <article v-for="p in store.pairs" :key="p.id" class="card pair">
        <div class="head">
          <span class="badge" :class="tone(p)"><Icon :name="p.status.phase === 'syncing' ? 'sync' : p.status.phase === 'error' || p.status.phase === 'confirm' ? 'warning' : p.paused ? 'pause' : 'check'" :size="18" :class="{ spin: p.status.phase === 'syncing' }" /></span>
          <div class="names">
            <h2 class="ellipsis">{{ label(p) }}</h2>
            <div class="ends muted">
              <button class="link ellipsis" title="Abrir la carpeta de este PC" @click="openPath(p.local)"><Icon name="pc" :size="14" /> {{ p.local }}</button>
              <span class="arrow">{{ p.mode === 'both' ? '⇄' : p.mode === 'up' ? '→' : '←' }}</span>
              <span class="ellipsis"><Icon name="cloud" :size="14" /> {{ p.space_name }}{{ p.remote === '/' ? '' : p.remote }}</span>
            </div>
          </div>
          <span class="pill" :class="tone(p)">{{ phaseText(p) }}</span>
        </div>

        <div v-if="p.status.phase === 'syncing' && p.status.todo" class="progress">
          <div class="bar"><i :style="{ width: `${Math.round((p.status.done / p.status.todo) * 100)}%` }" /></div>
          <span class="muted">{{ p.status.done }} de {{ p.status.todo }}</span>
        </div>
        <p v-if="p.status.message" class="message" :class="{ bad: p.status.phase === 'error' }">{{ p.status.message }}</p>

        <div v-if="p.status.phase === 'confirm'" class="confirm">
          <p><strong>Se borraron en este PC {{ p.status.confirm_there.length }} archivos</strong> que también están en El Archivador. ¿Los borro allí también?</p>
          <ul class="paths"><li v-for="x in p.status.confirm_there.slice(0, 6)" :key="x">{{ x }}</li><li v-if="p.status.confirm_there.length > 6" class="muted">y {{ p.status.confirm_there.length - 6 }} más</li></ul>
          <div class="row">
            <button class="btn danger" @click="api.confirm(p.id, true)"><Icon name="trash" /> Borrarlos en El Archivador</button>
            <button class="btn primary" @click="api.confirm(p.id, false)"><Icon name="download" /> Recuperarlos aquí</button>
          </div>
        </div>

        <div class="meta muted">
          <span v-if="p.status.last_sync">Última vez {{ when(p.status.last_sync) }}</span>
          <span v-if="p.status.files">{{ p.status.files }} archivos · {{ bytes(p.status.bytes) }}</span>
          <span>{{ modeText[p.mode] }}</span>
          <span v-if="p.excludes.length">Sin {{ p.excludes.join(', ') }}</span>
        </div>

        <details v-if="p.status.conflicts.length" class="issues warn">
          <summary><Icon name="warning" :size="15" /> {{ p.status.conflicts.length }} {{ p.status.conflicts.length === 1 ? 'conflicto' : 'conflictos' }}: se guardaron las dos versiones</summary>
          <p class="muted">La copia de este PC lleva «conflicto» en el nombre, al lado de la del Archivador. Quédate con la buena y borra la otra.</p>
          <ul class="paths"><li v-for="c in p.status.conflicts" :key="c"><button class="link" @click="reveal(p.local, c)">{{ c }}</button></li></ul>
        </details>
        <details v-if="p.status.failures.length" class="issues bad">
          <summary><Icon name="warning" :size="15" /> {{ p.status.failures.length }} pendientes (se reintentan solos)</summary>
          <ul class="paths"><li v-for="[f, why] in p.status.failures.slice(0, 30)" :key="f"><strong>{{ f }}</strong> — {{ why }}</li></ul>
        </details>
        <details v-if="p.status.skipped.length" class="issues">
          <summary>{{ p.status.skipped.length }} {{ linux ? 'sin sincronizar (por su nombre)' : 'solo en El Archivador (no pueden estar en Windows)' }}</summary>
          <ul class="paths"><li v-for="[f, why] in p.status.skipped.slice(0, 30)" :key="f"><strong>{{ f }}</strong> — {{ why }}</li></ul>
        </details>

        <footer>
          <button class="btn small" :disabled="p.paused" @click="api.syncNow(p.id)"><Icon name="refresh" :size="15" /> Sincronizar ahora</button>
          <button class="btn small" @click="api.updatePair(p.id, p.mode, p.excludes, !p.paused)"><Icon :name="p.paused ? 'play' : 'pause'" :size="15" /> {{ p.paused ? 'Reanudar' : 'Pausar' }}</button>
          <button class="btn small ghost" @click="edit(p)"><Icon name="settings" :size="15" /> Opciones</button>
          <button class="btn small ghost danger" style="margin-left:auto" @click="stop(p)">Dejar de sincronizar</button>
        </footer>
      </article>
    </div>

    <!-- a new pair, or a pair's options -->
    <div v-if="wizard" class="overlay" @mousedown.self="wizard = null">
      <form class="card dialog" @submit.prevent="save">
        <header>
          <h2>{{ wizard.id ? 'Opciones de la carpeta' : 'Sincronizar una carpeta' }}</h2>
          <p v-if="!wizard.id">La primera vez solo se suma: lo que está en un lado y no en el otro se copia. No se borra nada.</p>
        </header>
        <div class="body">
          <template v-if="!wizard.id">
            <label class="field">
              <span>Carpeta de este PC</span>
              <div class="pick">
                <input class="input" v-model="wizard.local" :placeholder="linux ? '/home/deck/Documents' : 'C:\\Users\\…\\Documentos'" />
                <button type="button" class="btn" @click="pickLocal">Elegir…</button>
              </div>
              <small>Si no existe, se crea.</small>
            </label>
            <label class="field">
              <span>Carpeta del Archivador</span>
              <div class="pick">
                <input class="input" :value="wizard.space ? `${wizard.spaceName}${wizard.remote === '/' ? '' : wizard.remote}` : ''" readonly placeholder="Elige una carpeta" @click="choosing = true" />
                <button type="button" class="btn" @click="choosing = true">Elegir…</button>
              </div>
            </label>
          </template>
          <div class="field">
            <span>Cómo</span>
            <label v-for="m in (['both', 'up', 'down'] as Mode[])" :key="m" class="mode" :class="{ on: wizard.mode === m }">
              <input type="radio" :value="m" v-model="wizard.mode" />
              <div><strong>{{ modeText[m] }}</strong><small>{{ modeHelp[m] }}</small></div>
            </label>
          </div>
          <div class="field">
            <span>Qué carpetas se sincronizan</span>
            <ExcludeTree :space="wizard.space" :root="wizard.remote" v-model="wizard.excludes" />
          </div>
          <details class="advanced" :open="advancedOpen">
            <summary>Avanzado: dejar fuera por nombre o con comodines</summary>
            <label class="field">
              <textarea class="input" rows="3" v-model="advanced" placeholder="*.bak&#10;node_modules" />
              <small>Un patrón por línea: un nombre (<code>node_modules</code>, en cualquier carpeta) o con comodines (<code>*.bak</code>). Los archivos de Windows y de Office (<code>desktop.ini</code>, <code>~$…</code>, temporales) nunca se sincronizan.</small>
            </label>
          </details>
          <p v-if="wizardError" class="bad">{{ wizardError }}</p>
        </div>
        <footer>
          <button type="button" class="btn" @click="wizard = null">Cancelar</button>
          <button class="btn primary" :disabled="busy || (!wizard.id && (!wizard.local || !wizard.space))">{{ busy ? 'Un momento…' : wizard.id ? 'Guardar' : 'Sincronizar' }}</button>
        </footer>
      </form>
    </div>
    <FolderPicker v-if="choosing && wizard" title="Carpeta del Archivador" subtitle="La que se mantendrá igual que la de este PC." confirm="Esta carpeta"
                  :start-space="wizard.space || undefined" :start-path="wizard.remote" @close="choosing = false" @pick="picked" />
  </section>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { confirm, pickLocal as pickFromPC } from '../lib/dialogs'
import { openPath, revealItemInDir } from '@tauri-apps/plugin-opener'
import { homeDir, join } from '@tauri-apps/api/path'
import Icon from '../components/Icon.vue'
import FolderPicker from '../components/FolderPicker.vue'
import ExcludeTree from '../components/ExcludeTree.vue'
import { api, bytes, baseName, errorText, when, type Mode, type Pair } from '../lib/api'
import { linux, sep } from '../lib/platform'
import { store, toast } from '../lib/store'

const modeText: Record<Mode, string> = { both: 'En los dos sentidos', up: 'Solo subir', down: 'Solo bajar' }
const modeHelp: Record<Mode, string> = {
  both: 'Lo que cambies aquí o en El Archivador (o en otro PC) llega al otro lado, también los borrados.',
  up: 'Copia de seguridad: lo de este PC sube y se mantiene al día allí; lo que se cambie allí no baja.',
  down: 'Lo del Archivador baja y se mantiene al día aquí; lo que cambies aquí no sube (si borras algo, vuelve).',
}

interface Wizard { id: number | null; local: string; space: string; spaceName: string; remote: string; mode: Mode; excludes: string[]; paused: boolean }
const wizard = ref<Wizard | null>(null)
const wizardError = ref('')
const choosing = ref(false)
const busy = ref(false)
const advancedOpen = ref(false)

/** The wildcard and bare-name rules (the tree's folders start with «/»), one per line. */
const advanced = computed({
  get: () => (wizard.value?.excludes || []).filter((p) => !p.trim().startsWith('/')).join('\n'),
  set: (text: string) => {
    if (!wizard.value) return
    const typed = text.split('\n').map((x) => x.trim()).filter((x) => x && !x.startsWith('/'))
    wizard.value.excludes = [...wizard.value.excludes.filter((p) => p.trim().startsWith('/')), ...typed]
  },
})

/** A new pair, maybe with its cloud's folder already chosen (from the Nube view): then this PC's folder is
 *  suggested, with the same name, in «El Archivador» of the user's folder. */
async function startWizard(remote?: { space: string; spaceName: string; path: string }) {
  wizardError.value = ''
  const name = remote ? (remote.path === '/' ? remote.spaceName : baseName(remote.path)) : ''
  const local = name ? await join(await homeDir(), 'El Archivador', name) : ''
  wizard.value = { id: null, local, space: remote?.space || '', spaceName: remote?.spaceName || '', remote: remote?.path || '/', mode: 'both', excludes: [], paused: false }
  advancedOpen.value = false
}
defineExpose({ startWizard })

function edit(p: Pair) {
  wizardError.value = ''
  wizard.value = { id: p.id, local: p.local, space: p.space, spaceName: p.space_name, remote: p.remote, mode: p.mode, excludes: [...p.excludes], paused: p.paused }
  advancedOpen.value = p.excludes.some((x) => !x.trim().startsWith('/'))
}

async function pickLocal() {
  const dir = await pickFromPC({ mode: 'folder', title: 'Carpeta de este PC', subtitle: 'La que se mantendrá igual que la del Archivador. Puedes crear una nueva.', ok: 'Esta carpeta', start: wizard.value?.local || null })
  if (dir && wizard.value) wizard.value.local = dir[0]
}

function picked(v: { space: string; spaceName: string; path: string }) {
  if (wizard.value) Object.assign(wizard.value, { space: v.space, spaceName: v.spaceName, remote: v.path })
  choosing.value = false
}

async function save() {
  const w = wizard.value
  if (!w) return
  const excludes = w.excludes.map((s) => s.trim()).filter(Boolean)
  busy.value = true
  wizardError.value = ''
  try {
    if (w.id) await api.updatePair(w.id, w.mode, excludes, w.paused)
    else await api.addPair({ local: w.local, space: w.space, spaceName: w.spaceName, remote: w.remote, mode: w.mode, excludes })
    wizard.value = null
  } catch (e) {
    wizardError.value = errorText(e)
  } finally {
    busy.value = false
  }
}

async function stop(p: Pair) {
  const ok = await confirm({ title: `¿Dejar de sincronizar «${label(p)}»?`, text: 'No se borra nada: la carpeta de este PC y la del Archivador se quedan como están.', ok: 'Dejar de sincronizar' })
  if (ok) await api.removePair(p.id)
}

function label(p: Pair) {
  return p.remote === '/' ? p.space_name : baseName(p.remote)
}

function tone(p: Pair) {
  if (p.paused || p.status.phase === 'paused') return 'neutral'
  return { idle: 'ok', syncing: 'accent', confirm: 'warn', waiting: 'warn', offline: 'warn', error: 'danger', paused: 'neutral' }[p.status.phase]
}

function phaseText(p: Pair) {
  if (p.paused) return 'En pausa'
  return { idle: 'Al día', syncing: 'Sincronizando', paused: 'En pausa', waiting: 'Esperando la cuenta', offline: 'Sin conexión', error: 'Detenida', confirm: 'Confirma los borrados' }[p.status.phase]
}

async function reveal(root: string, rel: string) {
  try { await revealItemInDir(`${root}${sep}${rel.replace(/\//g, sep)}`) } catch (e) { toast(errorText(e), true) }
}
</script>

<style scoped>
.sync { height: 100%; overflow: auto; padding: 18px 22px 28px; display: flex; flex-direction: column; gap: 14px; }
.top { display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; flex-wrap: wrap; }
h1 { margin: 0; font-size: 20px; }
.top p { margin: 4px 0 0; }
.pairs { display: grid; gap: 12px; }
.pair { padding: 16px 18px; display: grid; gap: 10px; }
.head { display: grid; grid-template-columns: 40px minmax(0, 1fr) auto; gap: 12px; align-items: center; }
.badge { width: 40px; height: 40px; border-radius: 11px; display: grid; place-items: center; }
.badge.ok { background: var(--ok-soft); color: var(--ok); }
.badge.accent { background: var(--accent-soft); color: var(--accent); }
.badge.warn { background: var(--warn-soft); color: var(--warn); }
.badge.danger { background: var(--danger-soft); color: var(--danger); }
.badge.neutral { background: var(--surface-3); color: var(--muted); }
.spin { animation: spin 1.4s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
.names { min-width: 0; }
h2 { margin: 0 0 3px; font-size: 16px; }
.ends { display: flex; align-items: center; gap: 8px; font-size: 13px; min-width: 0; }
.ends > * { flex: 0 1 auto; }
.ends > .link { flex: 0 3 auto; }
.arrow { font-weight: 700; color: var(--faint); flex: none !important; }
.link { border: 0; background: transparent; padding: 0; color: inherit; cursor: pointer; text-align: left; font: inherit; }
.link:hover { color: var(--accent); text-decoration: underline; }
.progress { display: grid; grid-template-columns: 1fr auto; gap: 10px; align-items: center; font-size: 12.5px; }
.message { margin: 0; font-size: 13px; }
.message.bad, .bad { color: var(--danger); }
.meta { display: flex; flex-wrap: wrap; gap: 4px 16px; font-size: 12.5px; }
.confirm { background: var(--warn-soft); border-radius: 10px; padding: 12px 14px; display: grid; gap: 8px; }
.confirm p { margin: 0; }
.confirm .row { display: flex; gap: 8px; flex-wrap: wrap; }
.paths { margin: 0; padding-left: 18px; font-size: 12.5px; display: grid; gap: 3px; max-height: 180px; overflow: auto; }
.issues { font-size: 13px; }
.issues summary { cursor: pointer; font-weight: 600; display: flex; align-items: center; gap: 6px; }
.issues.warn summary { color: var(--warn); }
.issues.bad summary { color: var(--danger); }
.issues p { margin: 6px 0; }
.pair footer { display: flex; gap: 6px; flex-wrap: wrap; padding-top: 4px; border-top: 1px solid var(--line); padding-top: 10px; }
.pick { display: flex; gap: 8px; }
.advanced summary { cursor: pointer; color: var(--muted); font-size: 13px; }
.advanced[open] summary { margin-bottom: 8px; }
.mode { display: flex; gap: 10px; align-items: flex-start; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; cursor: pointer; }
.mode.on { border-color: var(--accent); background: var(--accent-soft); }
.mode input { margin-top: 3px; accent-color: var(--accent); }
.mode div { display: grid; gap: 2px; }
.mode small { color: var(--muted); line-height: 1.4; }
code { font-size: 12px; background: var(--surface-3); padding: 1px 5px; border-radius: 5px; }
</style>
