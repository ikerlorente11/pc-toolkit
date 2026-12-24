<template>
  <section class="transfers">
    <header class="top">
      <div>
        <h1>Transferencias</h1>
        <p class="muted">
          <template v-if="t.uploads || t.downloads">
            <span v-if="t.uploads"><Icon name="upload" :size="14" /> {{ t.uploads }} · {{ speed(t.speed_up) || 'esperando' }}<template v-if="eta(t.left_up, t.speed_up)"> · quedan {{ eta(t.left_up, t.speed_up) }}</template></span>
            <span v-if="t.downloads"><Icon name="download" :size="14" /> {{ t.downloads }} · {{ speed(t.speed_down) || 'esperando' }}<template v-if="eta(t.left_down, t.speed_down)"> · quedan {{ eta(t.left_down, t.speed_down) }}</template></span>
          </template>
          <template v-else>Nada en marcha.</template>
        </p>
      </div>
      <div class="actions">
        <button class="btn" @click="api.pauseAll(!store.paused)">
          <Icon :name="store.paused ? 'play' : 'pause'" /> {{ store.paused ? 'Reanudar todo' : 'Pausar todo' }}
        </button>
        <button v-if="t.failed" class="btn" @click="api.retry()"><Icon name="refresh" /> Reintentar fallidas</button>
        <button v-if="active.length" class="btn ghost danger" @click="cancelAll">Cancelar todo</button>
        <button v-if="finished.length" class="btn ghost" @click="api.clear()">Limpiar terminadas</button>
      </div>
    </header>

    <div class="card list">
      <div v-if="!t.items.length" class="empty">
        <Icon name="transfers" :size="32" class="faint" />
        <h3>Sin transferencias</h3>
        <p>Lo que subas o bajes, y lo que muevan tus carpetas sincronizadas, aparece aquí.</p>
      </div>
      <template v-if="active.length">
        <h2>En curso <span class="faint">{{ t.running + t.queued }}</span></h2>
        <Row v-for="x in active" :key="x.id" :x="x" />
        <p v-if="t.running + t.queued > active.length" class="more muted">y {{ t.running + t.queued - active.length }} más en cola</p>
      </template>
      <template v-if="finished.length">
        <h2>Terminadas</h2>
        <Row v-for="x in finished" :key="x.id" :x="x" />
      </template>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, defineComponent, h } from 'vue'
import { confirm } from '../lib/dialogs'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import Icon from '../components/Icon.vue'
import { api, bytes, eta, speed, when, type Transfer } from '../lib/api'
import { folderOf } from '../lib/platform'
import { store } from '../lib/store'

const t = computed(() => store.transfers)
const active = computed(() => t.value.items.filter((x) => ['queued', 'running', 'paused'].includes(x.status)))
const finished = computed(() => t.value.items.filter((x) => ['done', 'failed', 'cancelled'].includes(x.status)))

async function cancelAll() {
  if (await confirm({ title: '¿Cancelar todas las transferencias?', text: 'Se cancelan las que están en curso y en cola. Las de carpetas sincronizadas se vuelven a intentar en la próxima ronda.', ok: 'Cancelar todo', cancel: 'No', danger: true })) api.cancelAll()
}

const label: Record<string, string> = { queued: 'En cola', running: '', paused: 'En pausa', done: 'Hecho', failed: 'Falló', cancelled: 'Cancelada' }

/** One transfer: what, where, how far, and its buttons. */
const Row = defineComponent({
  props: { x: { type: Object as () => Transfer, required: true } },
  setup(props) {
    return () => {
      const x = props.x
      const pct = x.size ? Math.min(100, (x.done / x.size) * 100) : x.status === 'done' ? 100 : 0
      const where = x.kind === 'upload' ? `a ${x.remote.split('/').slice(0, -1).join('/') || '/'}` : `a ${folderOf(x.local)}`
      const btn = (icon: string, title: string, on: () => void) => h('button', { class: 'icon-btn', title, onClick: on }, [h(Icon, { name: icon, size: 16 })])
      const buttons = []
      if (x.status === 'running' || x.status === 'queued') {
        if (x.pair === null) buttons.push(btn('pause', 'Pausar', () => api.pause(x.id)))
        buttons.push(btn('x', 'Cancelar', () => api.cancel(x.id)))
      } else if (x.status === 'paused') {
        buttons.push(btn('play', 'Reanudar', () => api.resume(x.id)), btn('x', 'Cancelar', () => api.cancel(x.id)))
      } else if (x.status === 'failed' && x.pair === null) {
        buttons.push(btn('refresh', 'Reintentar', () => api.resume(x.id)))
      } else if (x.status === 'done' && x.kind === 'download') {
        buttons.push(btn('open', 'Mostrar en la carpeta', () => revealItemInDir(x.local)))
      }
      const detail = x.status === 'running'
        ? `${bytes(x.done)} de ${bytes(x.size)}${x.speed ? ` · ${speed(x.speed)}` : ''}`
        : x.status === 'failed' ? (x.error || 'Falló')
        : x.status === 'done' ? `${bytes(x.size)} · ${when(x.finished)}`
        : `${label[x.status]}${x.error ? ` · ${x.error}` : ''} · ${bytes(x.size)}`
      return h('div', { class: ['trow', x.status] }, [
        h('span', { class: ['kind', x.kind] }, [h(Icon, { name: x.kind === 'upload' ? 'upload' : 'download', size: 16 })]),
        h('div', { class: 'what' }, [
          h('div', { class: 'line' }, [
            h('strong', { class: 'ellipsis', title: x.kind === 'upload' ? x.local : x.remote }, x.name),
            x.pair !== null ? h('span', { class: 'pill neutral tiny' }, 'sincronización') : null,
          ]),
          ['running', 'paused', 'queued'].includes(x.status) ? h('div', { class: 'bar' }, [h('i', { style: { width: `${pct}%` } })]) : null,
          h('div', { class: ['sub', 'ellipsis', x.status === 'failed' ? 'bad' : 'muted'] }, `${detail} · ${where}`),
        ]),
        h('div', { class: 'btns' }, buttons),
      ])
    }
  },
})
</script>

<style scoped>
.transfers { height: 100%; display: flex; flex-direction: column; gap: 14px; padding: 18px 22px; min-height: 0; }
.top { display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; flex-wrap: wrap; }
h1 { margin: 0; font-size: 20px; }
.top p { margin: 4px 0 0; display: flex; gap: 16px; }
.actions { display: flex; gap: 8px; flex-wrap: wrap; }
.list { flex: 1; overflow: auto; min-height: 0; }
h2 { margin: 0; padding: 14px 16px 6px; font-size: 13px; text-transform: uppercase; letter-spacing: .04em; color: var(--faint); }
.more { padding: 10px 16px; margin: 0; }
:deep(.trow) { display: grid; grid-template-columns: 34px minmax(0, 1fr) auto; gap: 12px; align-items: center; padding: 10px 16px; border-bottom: 1px solid var(--line); }
:deep(.trow:last-child) { border-bottom: 0; }
:deep(.kind) { display: grid; place-items: center; width: 32px; height: 32px; border-radius: 9px; }
:deep(.kind.upload) { background: var(--accent-soft); color: var(--accent); }
:deep(.kind.download) { background: var(--ok-soft); color: var(--ok); }
:deep(.trow.failed .kind) { background: var(--danger-soft); color: var(--danger); }
:deep(.what) { display: grid; gap: 5px; min-width: 0; }
:deep(.line) { display: flex; align-items: center; gap: 8px; min-width: 0; }
:deep(.sub) { font-size: 12.5px; }
:deep(.sub.bad) { color: var(--danger); }
:deep(.tiny) { padding: 1px 7px; font-size: 11px; }
:deep(.btns) { display: flex; gap: 2px; }
</style>
