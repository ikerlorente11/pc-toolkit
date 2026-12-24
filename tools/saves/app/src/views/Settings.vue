<template>
  <div class="page">
    <header>
      <button class="icon-btn" aria-label="Volver a la biblioteca" @click="emit('close')"><Icon name="back" :size="20" /></button>
      <h1>Ajustes</h1>
      <span v-if="store.busy" class="status"><i class="spin" />{{ store.busy }}</span>
    </header>
    <div v-if="s" class="scroll">
      <section>
        <h2>Copias</h2>
        <div class="row">
          <div><strong>Carpeta de las copias</strong><small>{{ s.folder }}</small><small>Mejor en un disco distinto al de los juegos, o en una carpeta de tu nube. Al cambiarla se lleva el historial.{{ linux ? ' Si otro equipo ya guarda ahí, este tendrá su propia carpeta dentro.' : '' }}</small></div>
          <button class="btn small" @click="openDir(s.folder).catch(fail)">Abrir</button>
          <button class="btn small" :disabled="!!store.busy || moving" @click="folder">Cambiar</button>
        </div>
        <label class="row">
          <div><strong>Copias de cada juego</strong><small>Las más antiguas se borran solas. Las que tienen nombre, etiqueta o nota se quedan.</small></div>
          <select class="input" :value="s.versions" @change="set('Versions', $event)"><option v-for="n in [20, 50, 100, 200]" :key="n" :value="n">Al menos {{ n }}</option></select>
        </label>
        <label class="row">
          <div><strong>Mientras juegas</strong><small>Cada cuánto se guarda, como mucho, una copia nueva del mismo juego.</small></div>
          <select class="input" :value="s.interval" @change="set('Interval', $event)"><option v-for="n in [10, 30, 60]" :key="n" :value="n">{{ n === 60 ? 'Cada hora' : `Cada ${n} minutos` }}</option></select>
        </label>
      </section>

      <section>
        <h2>Sistemas</h2>
        <p>Lo que se ha encontrado en este {{ linux ? 'equipo' : 'PC' }}. Quita los que no quieras guardar.</p>
        <label v-for="y in systems" :key="y.Id" class="row">
          <div><strong>{{ y.Console ? `${y.Console} · ${y.Name}` : y.Name }}</strong><small>{{ count(y.Id) }}{{ y.Detail ? ` · ${y.Detail}` : '' }}</small></div>
          <input type="checkbox" class="switch" role="switch" :checked="!store.off.includes(y.Id)" @change="list('Off', y.Id, !checked($event))" />
        </label>
      </section>

      <section>
        <h2>Añadir</h2>
        <p>¿Falta un emulador? Elige la carpeta donde esté. Para un juego que no salga, elige la carpeta de sus partidas.</p>
        <div v-for="f in s.emuFolders" :key="f" class="row">
          <div><strong>Emuladores</strong><small>{{ f }}</small></div>
          <button class="icon-btn" :aria-label="`Quitar ${f}`" title="Quitar" @click="list('EmuFolders', f, false)"><Icon name="x" /></button>
        </div>
        <div v-for="c in s.custom" :key="c.Name" class="row">
          <div><strong>{{ c.Name }}</strong><small>{{ c.Path }}</small></div>
          <button class="icon-btn" :aria-label="`Quitar ${c.Name}`" title="Quitar" @click="change({ Action: 'custom', On: false, Name: c.Name })"><Icon name="x" /></button>
        </div>
        <div class="buttons">
          <button class="btn" @click="addEmulators"><Icon name="plus" :size="16" />Carpeta de emuladores</button>
          <button class="btn" @click="addGame"><Icon name="plus" :size="16" />Partidas de un juego</button>
        </div>
      </section>

      <section>
        <h2>Aplicación</h2>
        <label class="row">
          <div><strong>{{ linux ? 'Guardar siempre' : 'Iniciar con Windows' }}</strong><small>{{ linux ? 'Desde que se enciende, también en Modo Juego y sin abrir la app. Sin esto, solo se guardan las partidas mientras Partidas está abierta.' : s.managed ? 'Lo hace PC Toolkit: se cambia en su panel.' : 'En la bandeja, sin abrir la ventana. Solo se guardan las partidas mientras Partidas está en marcha.' }}</small></div>
          <input type="checkbox" class="switch" role="switch" :checked="s.managed || s.autostart" :disabled="s.managed" @change="autostart" />
        </label>
        <div class="row">
          <div><strong>Versión {{ s.version }}</strong><small>{{ update }}</small></div>
          <button class="btn small" @click="openLog().catch(fail)">Ver registro</button>
          <button class="btn small" :disabled="checking" @click="check">Buscar actualizaciones</button>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import * as api from '../lib/api'
import { openDir, openLog, type Request, type Settings, type System } from '../lib/api'
import { linux } from '../lib/platform'
import { plural } from '../lib/format'
import { act, scanSoon, store, toast } from '../lib/store'
import Icon from '../components/Icon.vue'

const emit = defineEmits<{ close: [] }>()
const s = ref<Settings | null>(null)
const moving = ref(false)
const checking = ref(false)
const update = ref('Se actualiza sola.')
const fail = (e: unknown) => toast(String(e), true)
watch(() => store.rev, () => void api.settings().then((v) => (s.value = v)).catch(fail), { immediate: true })

const systems = computed<System[]>(() => [...(s.value?.systems ?? []), { Id: 'pc', Name: 'Otros juegos de PC', Kind: 'store', Detail: 'de otras tiendas o ya desinstalados' }])
const count = (id: string) => { const n = store.games.filter((g) => g.System === id && g.Kind === 'game').length; return n ? plural(n, 'juego', 'juegos') : 'Sin partidas todavía' }
const checked = (e: Event) => (e.target as HTMLInputElement).checked

async function change(r: Request) { if (await act(r)) scanSoon() }
const set = (Name: 'Versions' | 'Interval', e: Event) => act({ Action: 'set', Name, Value: Number((e.target as HTMLSelectElement).value) })
const list = (List: 'Off' | 'EmuFolders', Value: string, On: boolean) => change({ Action: 'list', List, Value, On })
async function pick(title: string, start?: string) { try { return await api.pickFolder(title, start) } catch (e) { fail(e); return null } }
async function folder() {
  const f = await pick('Carpeta para las copias', s.value?.folder)
  if (!f) return
  moving.value = true
  await act({ Action: 'folder', Folder: f }, 'Las copias van ahora a la carpeta nueva')
  moving.value = false
}
async function addEmulators() { const f = await pick('Carpeta donde tienes el emulador (o varios)'); if (f) await list('EmuFolders', f, true) }
async function addGame() { const f = await pick('Carpeta con las partidas del juego'); if (f) await change({ Action: 'custom', On: true, Path: f }) }
async function autostart(e: Event) {
  try { await api.setAutostart(checked(e)) } catch (x) { fail(x) }
  s.value = await api.settings()
}
async function check() {
  checking.value = true
  update.value = 'Buscando…'
  try {
    const u = await api.checkUpdate()
    store.update = u.ready
    update.value = u.ready ? `La ${u.ready} está lista para instalar.` : 'Es la más reciente.'
  } catch { update.value = 'No se ha podido comprobar. ¿Hay internet?' }
  checking.value = false
}

const key = (e: KeyboardEvent) => { if (e.key === 'Escape') emit('close') }
onMounted(() => window.addEventListener('keydown', key))
onBeforeUnmount(() => window.removeEventListener('keydown', key))
</script>

<style scoped>
.page { display: flex; flex-direction: column; height: 100%; }
header { display: flex; align-items: center; gap: 10px; padding: 14px 20px 14px 14px; border-bottom: 1px solid var(--line); background: var(--surface); }
h1 { font-size: 19px; margin: 0; }
.status { margin-left: auto; color: var(--muted); font-size: 13px; display: flex; align-items: center; gap: 8px; }
.scroll { flex: 1; overflow: auto; padding: 4px 24px 40px; }
section { max-width: 720px; margin: 0 auto; }
h2 { font-size: 16px; margin: 26px 0 6px; }
section > p { margin: 0 0 6px; color: var(--muted); font-size: 13px; line-height: 1.5; }
.row { display: flex; align-items: center; gap: 10px; padding: 12px 0; border-bottom: 1px solid var(--line); }
.row > div { flex: 1; min-width: 0; margin-right: 12px; }
.row strong { font-size: 14px; }
.row small { display: block; color: var(--muted); font-size: 12.5px; line-height: 1.45; margin-top: 2px; overflow-wrap: anywhere; }
.row .input { width: 170px; flex: none; cursor: pointer; }
.buttons { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 14px; }
.switch { appearance: none; position: relative; width: 40px; height: 22px; margin: 0; border-radius: 99px; background: var(--faint); cursor: pointer; transition: background .15s; }
.switch::after { content: ''; position: absolute; left: 3px; top: 3px; width: 16px; height: 16px; border-radius: 50%; background: #fff; transition: transform .15s; }
.switch:checked { background: var(--accent); }
.switch:checked::after { transform: translateX(18px); background: var(--on-accent); }
.switch:disabled { opacity: .5; cursor: default; }
</style>
