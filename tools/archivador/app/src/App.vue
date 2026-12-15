<template>
  <div v-if="!store.ready" class="loading"><img src="/mark.svg" alt="" width="48" height="48" /></div>
  <Connect v-else-if="!store.account?.account || !store.account.ok" :reconnect="!!store.account?.account" />
  <div v-else class="shell">
    <aside class="side">
      <div class="brand">
        <img src="/mark.svg" alt="" width="30" height="30" />
        <div>
          <strong>El Archivador</strong>
          <span class="muted ellipsis">{{ store.account.account.name || store.account.account.user }}</span>
        </div>
      </div>
      <nav>
        <button v-for="v in views" :key="v.id" class="nav" :class="{ on: view === v.id }" @click="view = v.id">
          <Icon :name="v.icon" />
          <span>{{ v.label }}</span>
          <span v-if="v.badge()" class="badge" :class="v.tone?.()">{{ v.badge() }}</span>
        </button>
      </nav>
      <div class="state">
        <span class="dot" :class="store.overall.state"></span>
        <span class="ellipsis" :title="store.overall.text">{{ store.overall.text }}</span>
        <button class="icon-btn" :title="store.paused ? 'Reanudar todo' : 'Pausar todo'" @click="api.pauseAll(!store.paused)">
          <Icon :name="store.paused ? 'play' : 'pause'" :size="16" />
        </button>
      </div>
    </aside>
    <main class="main">
      <Cloud v-show="view === 'cloud'" ref="cloud" @sync-here="syncHere" />
      <Transfers v-if="view === 'transfers'" />
      <Sync v-show="view === 'sync'" ref="sync" />
      <Settings v-if="view === 'settings'" />
    </main>

    <div v-if="dragging" class="drop">
      <div class="card">
        <Icon name="upload" :size="34" />
        <strong>{{ view === 'cloud' ? `Suelta para subir a ${dropTarget}` : 'Suelta para subir a El Archivador' }}</strong>
      </div>
    </div>
    <FolderPicker v-if="store.sending.length" :title="store.sending.length === 1 ? `Subir «${baseName(store.sending[0])}» a…` : `Subir ${store.sending.length} elementos a…`"
                  subtitle="Elige la carpeta del Archivador donde van." confirm="Subir aquí"
                  @close="store.sending = []" @pick="sendTo" />
  </div>
  <div class="toasts">
    <div v-for="t in store.toasts" :key="t.id" class="toast card" :class="{ error: t.error }">{{ t.text }}</div>
  </div>
  <UpdateBanner />
  <Dialogs />
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { listen } from '@tauri-apps/api/event'
import Icon from './components/Icon.vue'
import FolderPicker from './components/FolderPicker.vue'
import Dialogs from './components/Dialogs.vue'
import UpdateBanner from './components/UpdateBanner.vue'
import Connect from './views/Connect.vue'
import Cloud from './views/Cloud.vue'
import Transfers from './views/Transfers.vue'
import Sync from './views/Sync.vue'
import Settings from './views/Settings.vue'
import { api, baseName, errorText } from './lib/api'
import { start, store, toast } from './lib/store'

type View = 'cloud' | 'transfers' | 'sync' | 'settings'
const view = ref<View>('cloud')
const cloud = ref<InstanceType<typeof Cloud> | null>(null)
const sync = ref<InstanceType<typeof Sync> | null>(null)
const dragging = ref(false)

const views: { id: View; label: string; icon: string; badge: () => string | number; tone?: () => string }[] = [
  { id: 'cloud', label: 'Nube', icon: 'cloud', badge: () => '' },
  { id: 'transfers', label: 'Transferencias', icon: 'transfers', badge: () => store.transfers.uploads + store.transfers.downloads || (store.transfers.failed ? '!' : ''), tone: () => (store.transfers.failed && !(store.transfers.uploads + store.transfers.downloads) ? 'bad' : '') },
  {
    id: 'sync', label: 'Sincronización', icon: 'sync',
    badge: () => store.pairs.some((p) => ['error', 'confirm'].includes(p.status.phase)) ? '!' : store.pairs.length || '',
    tone: () => store.pairs.some((p) => ['error', 'confirm'].includes(p.status.phase)) ? 'bad' : 'soft',
  },
  { id: 'settings', label: 'Ajustes', icon: 'settings', badge: () => '' },
]

const dropTarget = computed(() => {
  const w = cloud.value?.where()
  return w ? `${w.spaceName}${w.path === '/' ? '' : w.path}` : 'esta carpeta'
})

function syncHere(where: { space: string; spaceName: string; path: string }) {
  view.value = 'sync'
  sync.value?.startWizard(where)
}

async function sendTo(v: { space: string; path: string }) {
  const paths = store.sending
  store.sending = []
  try {
    await api.upload(paths, v.space, v.path)
    toast(paths.length === 1 ? `Subiendo ${baseName(paths[0])}…` : `Subiendo ${paths.length} elementos…`)
  } catch (e) {
    toast(errorText(e), true)
  }
}

onMounted(async () => {
  await start()
  // from the tray's panel: «Ajustes», «Ver todas»…
  await listen<string>('goto', (e) => { if (views.some((v) => v.id === e.payload)) view.value = e.payload as View })
  // files and folders dragged from Explorer: into the folder on screen (Nube), or else the window asks where
  await getCurrentWebview().onDragDropEvent(async (e) => {
    const p = e.payload
    if (p.type === 'enter' || p.type === 'over') dragging.value = !!store.account?.ok
    else if (p.type === 'leave') dragging.value = false
    else if (p.type === 'drop') {
      dragging.value = false
      if (!p.paths.length || !store.account?.ok) return
      const w = view.value === 'cloud' ? cloud.value?.where() : null
      if (w && w.space) {
        await api.upload(p.paths, w.space, w.path)
        toast(p.paths.length === 1 ? `Subiendo ${baseName(p.paths[0])}…` : `Subiendo ${p.paths.length} elementos…`)
      } else {
        store.sending = p.paths
      }
    }
  })
})
</script>

<style>
.loading { height: 100%; display: grid; place-items: center; }
.loading img { opacity: .5; }
.shell { height: 100%; display: grid; grid-template-columns: 236px minmax(0, 1fr); }
.side { display: flex; flex-direction: column; gap: 18px; padding: 18px 12px 12px; border-right: 1px solid var(--line); background: var(--bg); min-width: 0; }
.brand { display: flex; align-items: center; gap: 10px; padding: 0 8px; min-width: 0; }
.brand div { display: grid; min-width: 0; }
.brand strong { font-size: 15px; letter-spacing: -.01em; }
.brand span { font-size: 12.5px; }
.side nav { display: grid; gap: 2px; }
.nav { display: flex; align-items: center; gap: 11px; padding: 9px 10px; border: 0; border-radius: 9px; background: transparent; cursor: pointer; font-weight: 600; color: var(--muted); text-align: left; }
.nav:hover { background: var(--surface-3); color: var(--text); }
.nav.on { background: var(--accent-soft); color: var(--accent-text); }
.nav span:first-of-type { flex: 1; }
.nav .badge { min-width: 20px; height: 20px; padding: 0 6px; border-radius: 999px; background: var(--accent); color: var(--on-accent); font-size: 11.5px; font-weight: 700; display: grid; place-items: center; }
.nav .badge.soft { background: var(--surface-3); color: var(--muted); }
.nav .badge.bad { background: var(--danger); color: #fff; }
.state { margin-top: auto; display: flex; align-items: center; gap: 8px; padding: 8px 6px 8px 10px; border-radius: 10px; background: var(--surface); border: 1px solid var(--line); font-size: 12.5px; font-weight: 600; }
.state > span.ellipsis { flex: 1; }
.dot { width: 9px; height: 9px; border-radius: 50%; flex: none; background: var(--ok); }
.dot.syncing { background: var(--accent); animation: pulse 1.2s ease-in-out infinite; }
.dot.paused, .dot.none { background: var(--faint); }
.dot.error { background: var(--danger); }
.dot.confirm, .dot.offline, .dot.waiting { background: var(--warn); }
@keyframes pulse { 50% { opacity: .35; } }
.main { min-width: 0; min-height: 0; height: 100vh; overflow: hidden; }
.drop { position: fixed; inset: 0; z-index: 60; background: color-mix(in srgb, var(--accent) 14%, transparent); border: 3px dashed var(--accent); display: grid; place-items: center; pointer-events: none; }
.drop .card { padding: 22px 28px; display: grid; justify-items: center; gap: 10px; color: var(--accent); }
.drop strong { color: var(--text); }
.toasts { position: fixed; left: 50%; bottom: 18px; transform: translateX(-50%); display: grid; gap: 8px; z-index: 90; justify-items: center; pointer-events: none; }
.toast { padding: 9px 16px; font-weight: 600; font-size: 13px; max-width: 70vw; }
.toast.error { color: var(--danger); }
</style>
