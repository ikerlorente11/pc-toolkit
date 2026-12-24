<template>
  <div class="panel" @keydown.esc="api.hidePanel()" tabindex="-1">
    <header class="top">
      <img src="/mark.svg" alt="" width="26" height="26" />
      <div class="who">
        <strong>El Archivador</strong>
        <span class="muted ellipsis">{{ store.account?.account ? (store.account.account.name || store.account.account.user) : 'Sin cuenta' }}</span>
      </div>
      <button v-if="connected" class="icon-btn" :title="store.paused ? 'Reanudar todo' : 'Pausar todo'" @click="api.pauseAll(!store.paused)">
        <Icon :name="store.paused ? 'play' : 'pause'" :size="17" />
      </button>
      <button class="icon-btn" title="Abrir El Archivador" @click="api.openApp()"><Icon name="open" :size="17" /></button>
      <div class="more">
        <button class="icon-btn" title="Más" @click.stop="menu = !menu"><Icon name="dots" :size="17" /></button>
        <div v-if="menu" class="menu card" @click="menu = false">
          <button @click="api.openApp('cloud')"><Icon name="cloud" :size="16" /> La nube</button>
          <button @click="api.openApp('transfers')"><Icon name="transfers" :size="16" /> Transferencias</button>
          <button @click="api.openApp('sync')"><Icon name="sync" :size="16" /> Carpetas sincronizadas</button>
          <button @click="api.openApp('settings')"><Icon name="settings" :size="16" /> Ajustes</button>
          <hr />
          <button @click="api.quit()"><Icon name="x" :size="16" /> Salir de El Archivador</button>
        </div>
      </div>
    </header>

    <template v-if="!store.ready" />
    <div v-else-if="!connected" class="empty grow">
      <img src="/mark.svg" alt="" width="48" height="48" />
      <h3>{{ store.account?.account ? 'Vuelve a conectar tu cuenta' : 'Conecta tu Archivador' }}</h3>
      <p>Para subir, bajar y sincronizar carpetas con tu nube.</p>
      <button class="btn primary" @click="api.openApp()">Conectar</button>
    </div>
    <template v-else>
      <section class="hero" :class="store.overall.state">
        <span class="badge">
          <Icon :name="heroIcon" :size="22" :class="{ spin: store.overall.state === 'syncing' }" />
        </span>
        <div class="what">
          <strong class="ellipsis">{{ heroTitle }}</strong>
          <span class="muted ellipsis">{{ heroSub }}</span>
        </div>
      </section>

      <button v-if="attention" class="alert" @click="api.openApp('sync')">
        <Icon name="warning" :size="16" />
        <span class="ellipsis">{{ attention }}</span>
        <Icon name="chevron" :size="15" />
      </button>

      <nav class="tabs">
        <button :class="{ on: tab === 'activity' }" @click="tab = 'activity'">Actividad <span v-if="active.length" class="count">{{ store.transfers.running + store.transfers.queued }}</span></button>
        <button :class="{ on: tab === 'folders' }" @click="tab = 'folders'">Carpetas <span v-if="store.pairs.length" class="count soft">{{ store.pairs.length }}</span></button>
        <button v-if="tab === 'activity' && store.transfers.failed" class="retry" @click="api.retry()">Reintentar fallidas</button>
      </nav>

      <div class="list">
        <template v-if="tab === 'activity'">
          <div v-for="x in rows" :key="x.id" class="row" :class="[x.status, { link: canReveal(x) }]" @click="reveal(x)">
            <span class="kind" :class="x.kind">
              <Icon :name="x.kind === 'upload' ? 'upload' : 'download'" :size="15" />
            </span>
            <div class="what">
              <div class="line">
                <span class="name ellipsis" :title="x.name">{{ x.name }}</span>
                <span class="right" :class="{ bad: x.status === 'failed' }">{{ rightText(x) }}</span>
              </div>
              <div v-if="x.status === 'running' || x.status === 'paused'" class="bar"><i :style="{ width: pct(x) + '%' }" /></div>
              <div class="sub ellipsis" :class="{ bad: x.status === 'failed' }">{{ subText(x) }}</div>
            </div>
            <button v-if="['running', 'queued', 'paused'].includes(x.status)" class="icon-btn small" title="Cancelar" @click.stop="api.cancel(x.id)"><Icon name="x" :size="14" /></button>
          </div>
          <div v-if="!rows.length" class="empty">
            <Icon name="check" :size="28" class="faint" />
            <p>Nada subido ni bajado todavía. Arrastra archivos a la ventana de El Archivador, o usa «Enviar a › El Archivador» en el Explorador.</p>
          </div>
          <button v-if="hiddenRows" class="see-all" @click="api.openApp('transfers')">Ver las {{ store.transfers.items.length }} transferencias</button>
        </template>

        <template v-else>
          <div v-for="p in store.pairs" :key="p.id" class="row link" @click="openPath(p.local)" :title="`Abrir ${p.local}`">
            <span class="folder" :class="tone(p)">
              <Icon name="folder" :size="17" />
              <i class="dot" />
            </span>
            <div class="what">
              <div class="line">
                <span class="name ellipsis">{{ label(p) }}</span>
                <span class="right" :class="{ bad: tone(p) === 'danger', warn: tone(p) === 'warn' }">{{ phaseText(p) }}</span>
              </div>
              <div v-if="p.status.phase === 'syncing' && p.status.todo" class="bar"><i :style="{ width: Math.round((p.status.done / p.status.todo) * 100) + '%' }" /></div>
              <div class="sub ellipsis">{{ p.mode === 'both' ? '⇄' : p.mode === 'up' ? '↑' : '↓' }} {{ p.local }}</div>
            </div>
            <button class="icon-btn small" title="Sincronizar ahora" :disabled="p.paused" @click.stop="api.syncNow(p.id)"><Icon name="refresh" :size="14" /></button>
          </div>
          <div v-if="!store.pairs.length" class="empty">
            <Icon name="sync" :size="28" class="faint" />
            <p>Ninguna carpeta sincronizada todavía.</p>
          </div>
          <button class="see-all" @click="api.openApp('sync')"><Icon name="plus" :size="15" /> Sincronizar una carpeta</button>
        </template>
      </div>

      <footer class="storage" :title="storageTitle">
        <div class="line">
          <span><Icon name="cloud" :size="15" /> Almacenamiento</span>
          <span class="muted">{{ storageText }}</span>
        </div>
        <div v-if="space && space.total" class="bar" :class="{ full: share > 0.9 }"><i :style="{ width: Math.max(1, Math.round(share * 100)) + '%' }" /></div>
      </footer>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { openPath, revealItemInDir } from '@tauri-apps/plugin-opener'
import Icon from './components/Icon.vue'
import { api, baseName, bytes, eta, speed, when, type Pair, type Space, type Transfer } from './lib/api'
import { folderOf } from './lib/platform'
import { start, store } from './lib/store'

/**
 * The tray's panel (src-tauri/src/panel.rs): how it is going, what came and went, the synced folders and the space
 * left, at a glance; everything else is in the whole window.
 */
const tab = ref<'activity' | 'folders'>('activity')
const menu = ref(false)
const space = ref<Space | null>(null)
let spaceAt = 0
// «hace 3 min» moves on while the panel is open
const tick = ref(0)
setInterval(() => tick.value++, 30_000)

const connected = computed(() => !!store.account?.account && store.account.ok)

const active = computed(() => store.transfers.items.filter((x) => ['running', 'paused', 'queued'].includes(x.status)))
const LIMIT = 40
const rows = computed(() => {
  const running = active.value.slice().sort((a, b) => rank(a) - rank(b))
  const finished = store.transfers.items
    .filter((x) => ['done', 'failed', 'cancelled'].includes(x.status))
    .sort((a, b) => (b.finished || 0) - (a.finished || 0))
  return [...running, ...finished].slice(0, LIMIT)
})
const hiddenRows = computed(() => store.transfers.items.length > rows.value.length)
const rank = (x: Transfer) => ({ running: 0, paused: 1, queued: 2 } as Record<string, number>)[x.status] ?? 3

const lastSync = computed(() => Math.max(0, ...store.pairs.map((p) => p.status.last_sync || 0)))

const heroIcon = computed(() => ({ ok: 'check', syncing: 'sync', paused: 'pause', confirm: 'warning', error: 'warning', offline: 'cloud', waiting: 'warning', none: 'check' } as Record<string, string>)[store.overall.state] || 'check')
const heroTitle = computed(() => store.overall.text || 'Al día')
const heroSub = computed(() => {
  void tick.value
  const t = store.transfers
  switch (store.overall.state) {
    case 'syncing': {
      // the speed is already in the title: how much is left
      const left = t.left_up + t.left_down
      if (!left) return 'Comparando con la nube…'
      const time = eta(left, t.speed_up + t.speed_down)
      return time ? `Quedan ${time} · ${bytes(left)} por mover` : `${bytes(left)} por mover`
    }
    case 'paused': return 'Nada se sube ni se baja hasta que lo reanudes'
    case 'offline': return 'Sin conexión con la nube: se reintenta solo'
    case 'waiting': return 'La cuenta necesita que vuelvas a conectar'
    default:
      if (!store.pairs.length) return 'Ninguna carpeta sincronizada'
      return lastSync.value ? `Última comprobación ${when(lastSync.value)}` : 'Todo sincronizado'
  }
})

const attention = computed(() => {
  const confirm = store.pairs.find((p) => p.status.phase === 'confirm')
  if (confirm) return `«${label(confirm)}»: confirma los borrados`
  const error = store.pairs.find((p) => p.status.phase === 'error')
  if (error) return `«${label(error)}» está detenida`
  const conflicts = store.pairs.reduce((n, p) => n + p.status.conflicts.length, 0)
  if (conflicts) return conflicts === 1 ? 'Un archivo en conflicto: se guardaron las dos versiones' : `${conflicts} archivos en conflicto: se guardaron las dos versiones`
  return ''
})

function label(p: Pair) {
  return p.remote === '/' ? p.space_name : baseName(p.remote)
}
function pairName(id: number | null) {
  const p = store.pairs.find((x) => x.id === id)
  return p ? label(p) : 'Carpeta sincronizada'
}
function tone(p: Pair) {
  if (p.paused) return 'neutral'
  return ({ idle: 'ok', syncing: 'accent', confirm: 'warn', waiting: 'warn', offline: 'warn', error: 'danger', paused: 'neutral' } as Record<string, string>)[p.status.phase]
}
function phaseText(p: Pair) {
  void tick.value
  if (p.paused) return 'En pausa'
  if (p.status.phase === 'idle') return p.status.last_sync ? `Al día · ${when(p.status.last_sync)}` : 'Al día'
  return ({ syncing: 'Sincronizando', paused: 'En pausa', waiting: 'Esperando la cuenta', offline: 'Sin conexión', error: 'Detenida', confirm: 'Confirma los borrados' } as Record<string, string>)[p.status.phase]
}

const pct = (x: Transfer) => (x.size ? Math.min(100, Math.round((x.done / x.size) * 100)) : 0)
function rightText(x: Transfer) {
  void tick.value
  switch (x.status) {
    case 'running': return x.speed ? speed(x.speed) : `${pct(x)} %`
    case 'paused': return 'En pausa'
    case 'queued': return 'En cola'
    case 'failed': return 'Falló'
    case 'cancelled': return 'Cancelada'
    default: return when(x.finished)
  }
}
function subText(x: Transfer) {
  if (x.status === 'failed' && x.error) return x.error
  const size = x.status === 'running' ? `${bytes(x.done)} de ${bytes(x.size)}` : bytes(x.size)
  if (x.pair !== null) return `${size} · ${pairName(x.pair)}`
  if (x.kind === 'download') return `${size} · en ${baseName(folderOf(x.local))}`
  const folder = x.remote.slice(0, x.remote.lastIndexOf('/')) || '/'
  return `${size} · a ${folder === '/' ? 'la nube' : baseName(folder)}`
}
const canReveal = (x: Transfer) => x.status === 'done' && !!x.local
async function reveal(x: Transfer) {
  if (!canReveal(x)) return
  try { await revealItemInDir(x.local) } catch (_) { /* moved or deleted since */ }
}

const share = computed(() => (space.value && space.value.total ? space.value.used / space.value.total : 0))
const storageText = computed(() => {
  if (!space.value) return ''
  return space.value.total ? `${bytes(space.value.used)} de ${bytes(space.value.total)}` : `${bytes(space.value.used)} usados`
})
const storageTitle = computed(() => (space.value && space.value.total ? `Libres: ${bytes(Math.max(0, space.value.total - space.value.used))} en tu espacio personal` : 'Tu espacio personal'))

async function loadSpace(within = 60_000) {
  if (!connected.value || Date.now() - spaceAt < within) return
  spaceAt = Date.now()
  try {
    space.value = (await api.spaces()).find((s) => s.kind === 'personal') || null
  } catch (_) {
    spaceAt = 0
  }
}

// what was uploaded counts at once
watch(() => store.transfers.uploads, (n, before) => { if (n < before) loadSpace(5_000) })

onMounted(async () => {
  await start(true)
  loadSpace()
  await listen('panel-shown', () => {
    menu.value = false
    loadSpace()
    ;(document.querySelector('.panel') as HTMLElement | null)?.focus()
  })
  document.addEventListener('click', () => (menu.value = false))
})
</script>

<style>
html.panel, html.panel body { background: var(--surface); }
</style>

<style scoped>
.panel { height: 100vh; display: flex; flex-direction: column; outline: none; background: var(--surface); }
.top { display: flex; align-items: center; gap: 6px; padding: 12px 10px 10px 14px; }
.who { display: grid; flex: 1; min-width: 0; margin-left: 4px; line-height: 1.25; }
.who strong { font-size: 14px; }
.who span { font-size: 12px; }
.more { position: relative; }
.menu { position: absolute; right: 0; top: 34px; z-index: 10; min-width: 220px; padding: 6px; display: grid; }
.menu button { display: flex; align-items: center; gap: 10px; border: 0; background: transparent; padding: 8px 10px; border-radius: 7px; cursor: pointer; text-align: left; font-weight: 600; font-size: 13px; }
.menu button:hover { background: var(--surface-3); }
.menu hr { border: 0; border-top: 1px solid var(--line); margin: 4px 2px; }

.hero { display: flex; align-items: center; gap: 12px; margin: 0 12px; padding: 12px 14px; border-radius: 12px; background: var(--surface-2); }
.hero .badge { width: 42px; height: 42px; border-radius: 12px; display: grid; place-items: center; flex: none; background: var(--ok-soft); color: var(--ok); }
.hero.syncing .badge { background: var(--accent-soft); color: var(--accent); }
.hero.paused .badge, .hero.none .badge { background: var(--surface-3); color: var(--muted); }
.hero.confirm .badge, .hero.offline .badge, .hero.waiting .badge { background: var(--warn-soft); color: var(--warn); }
.hero.error .badge { background: var(--danger-soft); color: var(--danger); }
.hero .what { display: grid; min-width: 0; gap: 2px; }
.hero strong { font-size: 15px; }
.hero span { font-size: 12.5px; }
.spin { animation: spin 1.4s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }

.alert { display: flex; align-items: center; gap: 8px; margin: 8px 12px 0; padding: 8px 12px; border: 0; border-radius: 10px; background: var(--warn-soft); color: var(--warn); font-weight: 600; font-size: 12.5px; cursor: pointer; text-align: left; }
.alert span { flex: 1; }

.tabs { display: flex; align-items: center; gap: 4px; padding: 12px 12px 6px; border-bottom: 1px solid var(--line); }
.tabs button { border: 0; background: transparent; padding: 6px 10px; border-radius: 8px; cursor: pointer; font-weight: 700; font-size: 13px; color: var(--muted); display: inline-flex; align-items: center; gap: 6px; }
.tabs button:hover { background: var(--surface-3); }
.tabs button.on { background: var(--accent-soft); color: var(--accent-text); }
.tabs .count { min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; background: var(--accent); color: var(--on-accent); font-size: 11px; display: grid; place-items: center; }
.tabs .count.soft { background: var(--surface-3); color: var(--muted); }
.tabs .retry { margin-left: auto; color: var(--danger); font-weight: 600; font-size: 12px; }

.list { flex: 1; overflow: auto; min-height: 0; padding: 4px 0; }
.row { display: grid; grid-template-columns: 30px minmax(0, 1fr) auto; gap: 10px; align-items: center; padding: 8px 10px 8px 14px; }
.row.link { cursor: pointer; }
.row:hover { background: var(--surface-2); }
.row .icon-btn.small { width: 26px; height: 26px; opacity: 0; }
.row:hover .icon-btn.small { opacity: 1; }
.kind { width: 30px; height: 30px; border-radius: 9px; display: grid; place-items: center; }
.kind.upload { background: var(--accent-soft); color: var(--accent); }
.kind.download { background: var(--ok-soft); color: var(--ok); }
.row.failed .kind { background: var(--danger-soft); color: var(--danger); }
.row.cancelled .kind, .row.queued .kind { background: var(--surface-3); color: var(--muted); }
.what { display: grid; gap: 3px; min-width: 0; }
.line { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
.name { font-weight: 600; font-size: 13px; flex: 1; }
.right { font-size: 11.5px; color: var(--faint); white-space: nowrap; }
.right.bad, .sub.bad { color: var(--danger); }
.right.warn { color: var(--warn); }
.sub { font-size: 12px; color: var(--muted); }
.bar { height: 4px; }
.folder { position: relative; width: 30px; height: 30px; border-radius: 9px; display: grid; place-items: center; background: var(--surface-3); color: #6366f1; }
.folder .dot { position: absolute; right: -1px; bottom: -1px; width: 10px; height: 10px; border-radius: 50%; border: 2px solid var(--surface); background: var(--ok); }
.folder.accent .dot { background: var(--accent); }
.folder.warn .dot { background: var(--warn); }
.folder.danger .dot { background: var(--danger); }
.folder.neutral .dot { background: var(--faint); }
.see-all { display: flex; align-items: center; justify-content: center; gap: 6px; width: calc(100% - 24px); margin: 6px 12px 8px; padding: 8px; border: 1px dashed var(--line); border-radius: 9px; background: transparent; cursor: pointer; color: var(--muted); font-weight: 600; font-size: 12.5px; }
.see-all:hover { background: var(--surface-2); color: var(--text); }
.empty { padding: 28px 22px; gap: 8px; }
.empty p { font-size: 12.5px; }
.grow { flex: 1; }

.storage { border-top: 1px solid var(--line); padding: 10px 14px 12px; display: grid; gap: 7px; font-size: 12.5px; font-weight: 600; }
.storage .line { justify-content: space-between; }
.storage .line span:first-child { display: inline-flex; align-items: center; gap: 6px; }
.storage .bar { height: 6px; }
.storage .bar.full > i { background: var(--danger); }
</style>
