import { computed, reactive } from 'vue'
import * as api from './api'

export const store = reactive({
  ready: false, error: null as string | null, update: null as string | null, games: [] as api.Game[], ignored: [] as string[], off: [] as string[], apart: {} as Record<string, api.Apart>, lastScan: null as string | null,
  busy: null as string | null, covers: {} as Record<string, string | null>, toast: null as { text: string; bad: boolean } | null, rev: 0
})
export const games = computed(() => store.games.filter((g) => !store.off.includes(g.System)))

let timer = 0
export function toast(text: string, bad = false) {
  store.toast = { text, bad }
  clearTimeout(timer)
  timer = window.setTimeout(() => (store.toast = null), bad ? 9000 : 3500)
}

export async function load() {
  const l = await api.library()
  Object.assign(store, { error: l.error, games: l.games, ignored: l.ignored, off: l.off, apart: l.apart, lastScan: l.lastScan, busy: await api.busy(), ready: true })
  store.rev++
  void loadCovers()
}

// a few at a time: those that have to be downloaded do not hold up the rest
let queue: api.Game[] = []
let running = 0
export function loadCovers() {
  const known = new Set(queue.map((g) => g.History))
  queue.push(...store.games.filter((g) => g.Kind === 'game' && !(g.History in store.covers) && !known.has(g.History)))
  while (running < 4 && queue.length) {
    running++
    void (async () => {
      for (let g = queue.shift(); g; g = queue.shift()) store.covers[g.History] = await api.cover(g).catch(() => null)
      running--
    })()
  }
}
export async function refreshCover(g: api.Game) {
  store.covers[g.History] = await api.cover(g).catch(() => null)
}

/** Asks for a change; the page repaints when it is done. False if it failed (and says why). */
export async function act(r: api.Request, done?: string): Promise<boolean> {
  try {
    await api.request(r)
    await load()
    if (done) toast(done)
    return true
  } catch (e) {
    await load()
    toast(String(e), true)
    return false
  }
}

export async function start() {
  let wait = 0
  await api.onChange(() => {
    clearTimeout(wait)
    wait = window.setTimeout(() => void load(), 150)
  })
  await load()
  // new versions: a minute after opening and every six hours
  const check = () => void api.checkUpdate().then((u) => (store.update = u.ready)).catch(() => {})
  setTimeout(() => { check(); setInterval(check, 6 * 36e5) }, 6e4)
  // the engine's process may have died without saying it had finished
  setInterval(async () => { if (store.busy) store.busy = await api.busy() }, 3000)
}

/** A scan for what has just changed in the settings, once for several changes in a row. */
let scan = 0
export function scanSoon() {
  clearTimeout(scan)
  scan = window.setTimeout(() => void act({ Action: 'scan' }), 1200)
}
