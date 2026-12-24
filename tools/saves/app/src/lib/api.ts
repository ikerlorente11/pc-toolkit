/** What the window asks Rust (src-tauri/src/lib.rs). In a plain browser (pnpm dev) it answers with made-up games. */
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export interface Game {
  Key: string; Name: string; System: string; Label: string; Platform: string; Kind: 'game' | 'system'; History: string
  Dirs: string[]; Count: number; Last: string | null; Bytes: number; Path: string | null; Branches: number; Tags: string[]
  /** its folder is synced with another device (only the engine for Linux says it) */
  Synced?: boolean
}
export interface Version {
  Id: string; When: string; Bytes: number; Parent: string | null; Branch: string
  Name: string; Tags: string[]; Note: string; Protected: boolean; Locked: boolean
  /** where it was played, if several devices share the folder */
  Device?: string
  /** only in another device: its folder there and its name in it */
  Store?: string; Version?: string
}
export interface Branch { Id: string; Name: string; From: string | null }
export interface History { Versions: Version[]; Branches: Branch[]; At: string | null; Active: string }
/** played in this device and in another one, each on its own: one has to be chosen */
export interface Apart { Device: string; Path: string; Version: string; When: string; Mine: string }
export interface Library { apart: Record<string, Apart>; games: Game[]; lastScan: string | null; ignored: string[]; off: string[]; error: string | null }
export interface System { Id: string; Name: string; Kind: 'store' | 'emulator'; Console?: string; Detail: string }
export interface Settings {
  folder: string; versions: number; interval: number; emuFolders: string[]; custom: { Name: string; Path: string }[]; systems: System[]
  autostart: boolean; managed: boolean; version: string
}

export type Request =
  | { Action: 'scan' }
  | { Action: 'backup'; Key: string; Name?: string; Tags?: string[] }
  | { Action: 'restore'; Key: string; Version: string; Branch?: string; Fork?: boolean }
  | { Action: 'take'; Key: string; Store: string; Version: string }
  | { Action: 'keep'; Key: string }
  | { Action: 'delete'; Key: string; Version: string }
  | { Action: 'edit'; Key: string; Version: string; Name?: string; Tags?: string[]; Note?: string; Protected?: boolean }
  | { Action: 'branch'; Key: string; Branch: string; Name: string }
  | { Action: 'ignore'; Key: string; On: boolean }
  | { Action: 'rename'; Key: string; Name: string }
  | { Action: 'set'; Name: 'Versions' | 'Interval'; Value: number }
  | { Action: 'list'; List: 'Off' | 'EmuFolders'; Value: string; On: boolean }
  | { Action: 'custom'; On: true; Path: string }
  | { Action: 'custom'; On: false; Name: string }
  | { Action: 'folder'; Folder: string }

const real = '__TAURI_INTERNALS__' in window
const call = async <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
  real ? invoke<T>(cmd, args) : ((await import('./mock')).answer(cmd, args) as T)
/** PowerShell writes a list of one as the element itself, and an empty one as null. */
const list = <T>(v: T[] | T | null | undefined): T[] => (Array.isArray(v) ? v : v == null ? [] : [v])

export async function library(): Promise<Library> {
  const l = await call<Library>('library')
  return { ...l, apart: l.apart ?? {}, ignored: list(l.ignored), off: list(l.off), games: list(l.games).map((g) => ({ ...g, Tags: list(g.Tags), Dirs: list(g.Dirs), Platform: g.Platform || g.Label, Kind: g.Kind || 'game' })) }
}
export async function history(g: Game): Promise<History> {
  const h = await call<History>('history', { file: g.History })
  return { ...h, Branches: list(h.Branches), Versions: list(h.Versions).map((v) => ({ ...v, Tags: list(v.Tags) })) }
}
export const busy = () => call<string | null>('busy')
export const request = (r: Request) => call<void>('request', { request: r })
export const openDir = (path: string) => call<void>('open_dir', { path })
export const openLog = () => call<void>('open_log')
export const setAutostart = (on: boolean) => call<void>('set_autostart', { on })
export async function settings(): Promise<Settings> {
  const s = await call<Settings>('settings')
  return { ...s, emuFolders: list(s.emuFolders), custom: list(s.custom), systems: list(s.systems) }
}
export interface Update { current: string; latest: string | null; ready: string | null }
export const checkUpdate = () => call<Update>('update_check')
export const installUpdate = () => call<void>('update_install')
export async function pickFolder(title: string, start?: string): Promise<string | null> {
  const { open } = await import('@tauri-apps/plugin-dialog')
  return open({ title, directory: true, defaultPath: start })
}
export const knownTitles = () => call<string[]>('known_titles')
export const setCover = (g: Game, path: string | null) => call<void>('set_cover', { file: g.History, path })
export async function cover(g: Game): Promise<string | null> {
  const pc = !g.System.includes('|') && g.System !== 'custom'
  const p = await call<string | null>('cover', { file: g.History, key: g.Key, name: g.Name, pc })
  if (!p || !real) return p
  const cut = p.lastIndexOf('?')
  return convertFileSrc(p.slice(0, cut)) + p.slice(cut)
}
export async function pickImage(): Promise<string | null> {
  const { open } = await import('@tauri-apps/plugin-dialog')
  return open({ title: 'Elige una carátula', filters: [{ name: 'Imágenes', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] })
}
export const onChange = (fn: () => void) => (real ? listen('changed', fn) : Promise.resolve(() => {}))
