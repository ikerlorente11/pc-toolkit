import { reactive } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { api, type AccountView, type Overall, type Pair, type Snapshot } from './api'

/** What the whole window shares, kept up to date by Rust's events. */
export const store = reactive({
  ready: false,
  account: null as AccountView | null,
  transfers: { items: [], queued: 0, running: 0, failed: 0, speed_up: 0, speed_down: 0, paused: false, left_up: 0, left_down: 0, uploads: 0, downloads: 0 } as Snapshot,
  pairs: [] as Pair[],
  overall: { state: 'none', text: '', pairs: 0, conflicts: 0 } as Overall,
  paused: false,
  /** short messages at the bottom (copied, errors…) */
  toasts: [] as { id: number; text: string; error: boolean }[],
  /** files handed to the app (Send to, dropped on its icon or the window): the folder picker asks where */
  sending: [] as string[],
})

let toastId = 0
export function toast(text: string, error = false) {
  const id = ++toastId
  store.toasts.push({ id, text, error })
  setTimeout(() => { store.toasts = store.toasts.filter((t) => t.id !== id) }, error ? 7000 : 3500)
}

async function refreshOverall() {
  try {
    const o = await api.overview()
    store.overall = o.status
    store.paused = o.paused
  } catch (_) { /* the next event */ }
}

let overallTimer: any = null
function soon() {
  clearTimeout(overallTimer)
  overallTimer = setTimeout(refreshOverall, 150)
}

/** Listens to Rust and loads what there is. The panel leaves the files the app was opened with to the window. */
export async function start(panel = false) {
  await listen<Snapshot>('transfers', (e) => { store.transfers = e.payload; store.paused = e.payload.paused; soon() })
  await listen<Pair[]>('pairs', (e) => { store.pairs = e.payload; soon() })
  await listen<AccountView>('account', (e) => { store.account = e.payload; soon() })
  await listen<string>('notice', (e) => toast(e.payload, true))
  if (!panel) await listen<string[]>('send', (e) => { store.sending = e.payload })
  await listen<boolean>('paused', (e) => { store.paused = e.payload; soon() })
  const [account, transfers, pairs, launch] = await Promise.all([api.account(), api.transfers(), api.pairs(), panel ? [] : api.launchFiles()])
  store.account = account
  store.transfers = transfers
  store.pairs = pairs
  if (launch.length) store.sending = launch
  await refreshOverall()
  store.ready = true
}
