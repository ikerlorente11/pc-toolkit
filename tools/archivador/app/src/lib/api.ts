import { invoke } from '@tauri-apps/api/core'

// ---- what Rust sends (src-tauri/src) ----

export interface Account { url: string; user: string; name: string; lan_url: string | null }
export interface AccountView { account: Account | null; ok: boolean; lan: boolean; computer: string }

export interface Space { id: string; name: string; kind: 'personal' | 'project' | 'mountpoint'; etag: string; used: number; total: number }
export interface Entry { path: string; name: string; is_dir: boolean; size: number; mtime: number; etag: string; fileid: string; sha1: string | null; permissions: string
  /** a folder's icon (an id of folderIcons.ts), '' for the plain folder */
  icon?: string }
export interface Listing { folder: Entry; entries: Entry[] }

export type TransferStatus = 'queued' | 'running' | 'paused' | 'done' | 'failed' | 'cancelled'
export interface Transfer {
  id: number; kind: 'upload' | 'download'; name: string; local: string; space: string; remote: string
  size: number; done: number; status: TransferStatus; error: string | null; pair: number | null; speed: number; finished: number | null
}
export interface Snapshot {
  items: Transfer[]; queued: number; running: number; failed: number; speed_up: number; speed_down: number
  paused: boolean; left_up: number; left_down: number; uploads: number; downloads: number
}

export type Mode = 'both' | 'up' | 'down'
export type Phase = 'idle' | 'syncing' | 'paused' | 'waiting' | 'offline' | 'error' | 'confirm'
export interface PairStatus {
  phase: Phase; message: string | null; last_sync: number | null; done: number; todo: number; files: number; bytes: number
  conflicts: string[]; failures: [string, string][]; skipped: [string, string][]; confirm_here: string[]; confirm_there: string[]
}
export interface Pair {
  id: number; local: string; space: string; space_name: string; remote: string; mode: Mode; excludes: string[]
  paused: boolean; created: number; status: PairStatus
}

export interface Overall { state: 'ok' | 'syncing' | 'paused' | 'confirm' | 'error' | 'offline' | 'waiting' | 'none'; text: string; pairs: number; conflicts: number }
export interface Settings {
  parallel: number; limit_up: number; limit_down: number; notify: boolean; send_to: boolean; download_dir: string | null
  autostart: boolean; managed: boolean; version: string; computer: string
}

// ---- the commands ----

export interface Place { name: string; path: string; kind: string }
export interface LocalEntry { name: string; path: string; is_dir: boolean; size: number; mtime: number }
export interface LocalListing { path: string; parent: string | null; entries: LocalEntry[] }

export const api = {
  account: () => invoke<AccountView>('account_get'),
  connect: (url: string, user: string, password: string, lanUrl: string | null) =>
    invoke<AccountView>('account_connect', { url, user, password, lanUrl }),
  setLan: (lanUrl: string | null) => invoke<AccountView>('account_set_lan', { lanUrl }),
  disconnect: () => invoke<AccountView>('account_disconnect'),

  spaces: () => invoke<Space[]>('cloud_spaces'),
  list: (space: string, path: string) => invoke<Listing>('cloud_list', { space, path }),
  mkdir: (space: string, path: string) => invoke<void>('cloud_mkdir', { space, path }),
  rename: (space: string, from: string, to: string) => invoke<void>('cloud_rename', { space, from, to }),
  setIcon: (space: string, path: string, icon: string) => invoke<void>('cloud_set_icon', { space, path, icon }),
  remove: (space: string, paths: string[]) => invoke<void>('cloud_delete', { space, paths }),
  link: (space: string, item: string) => invoke<{ url: string; password: string }>('cloud_link', { space, item }),
  webUrl: (item: string) => invoke<string | null>('cloud_web_url', { item }),
  upload: (paths: string[], space: string, dest: string) => invoke<void>('cloud_upload', { paths, space, dest }),
  download: (items: Entry[], space: string, dest: string) => invoke<void>('cloud_download', { items, space, dest }),
  downloadsDir: () => invoke<string>('downloads_dir'),

  transfers: () => invoke<Snapshot>('transfers_get'),
  pause: (id: number) => invoke<void>('transfer_pause', { id }),
  resume: (id: number) => invoke<void>('transfer_resume', { id }),
  cancel: (id: number) => invoke<void>('transfer_cancel', { id }),
  pauseAll: (paused: boolean) => invoke<void>('transfers_pause_all', { paused }),
  clear: () => invoke<void>('transfers_clear'),
  retry: () => invoke<void>('transfers_retry'),
  cancelAll: () => invoke<void>('transfers_cancel_all'),

  pairs: () => invoke<Pair[]>('pairs_get'),
  addPair: (p: { local: string; space: string; spaceName: string; remote: string; mode: Mode; excludes: string[] }) => invoke<Pair>('pair_add', p),
  updatePair: (id: number, mode: Mode, excludes: string[], paused: boolean) => invoke<void>('pair_update', { id, mode, excludes, paused }),
  removePair: (id: number) => invoke<void>('pair_remove', { id }),
  syncNow: (id: number) => invoke<void>('pair_sync_now', { id }),
  confirm: (id: number, del: boolean) => invoke<void>('pair_confirm', { id, delete: del }),

  launchFiles: () => invoke<string[]>('launch_files'),
  sendTo: (on: boolean) => invoke<void>('settings_send_to', { on }),
  settings: () => invoke<Settings>('settings_get'),
  saveSettings: (s: { parallel: number; limitUp: number; limitDown: number; notify: boolean; downloadDir: string | null }) => invoke<void>('settings_set', s),
  autostart: (on: boolean) => invoke<void>('set_autostart', { on }),
  overview: () => invoke<{ status: Overall; paused: boolean }>('overview'),

  localPlaces: () => invoke<Place[]>('local_places'),
  localList: (path: string, files: boolean) => invoke<LocalListing>('local_list', { path, files }),
  localMkdir: (path: string) => invoke<void>('local_mkdir', { path }),

  openApp: (view?: string) => invoke<void>('panel_open', { view: view ?? null }),
  hidePanel: () => invoke<void>('panel_hide'),
  quit: () => invoke<void>('app_quit'),
}

// ---- formatting ----

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let v = n / 1024
  let i = 0
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++ }
  return `${v >= 100 ? v.toFixed(0) : v.toFixed(1).replace('.', ',')} ${units[i]}`
}

export function speed(n: number): string {
  return n > 0 ? `${bytes(Math.round(n))}/s` : ''
}

export function eta(left: number, perSecond: number): string {
  if (perSecond <= 1 || left <= 0) return ''
  const s = Math.round(left / perSecond)
  if (s < 60) return `${s} s`
  if (s < 3600) return `${Math.round(s / 60)} min`
  return `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`
}

export function when(unix: number | null): string {
  if (!unix) return ''
  const d = new Date(unix * 1000)
  const now = new Date()
  const diff = (now.getTime() - d.getTime()) / 1000
  if (diff < 60) return 'ahora mismo'
  if (diff < 3600) return `hace ${Math.round(diff / 60)} min`
  if (d.toDateString() === now.toDateString()) return `hoy, ${d.toLocaleTimeString('es-ES', { hour: '2-digit', minute: '2-digit' })}`
  return d.toLocaleDateString('es-ES', { day: 'numeric', month: 'short', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' })
}

export function joinPath(dir: string, name: string): string {
  return dir === '/' || dir === '' ? `/${name}` : `${dir.replace(/\/+$/, '')}/${name}`
}

export function parentPath(path: string): string {
  const i = path.replace(/\/+$/, '').lastIndexOf('/')
  return i <= 0 ? '/' : path.slice(0, i)
}

export function baseName(path: string): string {
  return path.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || path
}

export function errorText(e: unknown): string {
  return typeof e === 'string' ? e : (e as any)?.message || String(e)
}

/** The kind of a file by its extension, for its icon's colour (the Fresco theme's). */
export function fileKind(name: string): { kind: string; color: string } {
  const ext = name.split('.').pop()?.toLowerCase() || ''
  const groups: [string[], string, string][] = [
    [['pdf'], 'pdf', '#e11d48'],
    [['jpg', 'jpeg', 'png', 'gif', 'webp', 'heic', 'avif', 'bmp', 'tif', 'tiff', 'svg'], 'image', '#f97316'],
    [['mp3', 'flac', 'ogg', 'opus', 'm4a', 'wav', 'aac'], 'audio', '#c026d3'],
    [['mp4', 'mkv', 'mov', 'avi', 'webm'], 'video', '#0d9488'],
    [['zip', 'rar', '7z', 'tar', 'gz', 'cbz', 'cbr'], 'archive', '#f59e0b'],
    [['xls', 'xlsx', 'ods', 'csv'], 'spreadsheet', '#10b981'],
    [['ppt', 'pptx', 'odp'], 'presentation', '#f97316'],
    [['doc', 'docx', 'odt', 'txt', 'md', 'rtf', 'epub'], 'document', '#4f46e5'],
  ]
  for (const [exts, kind, color] of groups) if (exts.includes(ext)) return { kind, color }
  return { kind: 'file', color: '#7c8494' }
}
