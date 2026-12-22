/** Draws a game's history as Git does: a column per branch, the newest on top. */
import type { Branch, History, Version } from './api'

export interface Row { version: Version | null; branch: Branch; lane: number; here: boolean; head: boolean }
export interface Line { d: string; color: string }
export interface Graph { rows: Row[]; lines: Line[]; lanes: number }

export const ROW = 58
export const LANE = 22
const COLORS = ['var(--accent)', '#e0833a', '#6a7bf0', '#d4579b', '#2aa5b8', '#b08a1e', '#9a62dd', '#d3504a']
export const color = (lane: number) => COLORS[lane % COLORS.length]
export const x = (lane: number) => 16 + lane * LANE
const y = (row: number) => row * ROW + ROW / 2

/** `only`: the versions to show (all by default); the lines jump over the hidden ones. */
export function graph(h: History, only?: (v: Version) => boolean): Graph {
  const versions = only ? h.Versions.filter((v) => only(v) || v.Id === h.At) : h.Versions
  const heads = new Map<string, string>()
  for (const v of h.Versions) if (!heads.has(v.Branch)) heads.set(v.Branch, v.Id)
  const branch = (id: string) => h.Branches.find((b) => b.Id === id) ?? { Id: id, Name: id, From: null }

  const items: { version: Version | null; branch: string }[] = versions.map((v) => ({ version: v, branch: v.Branch }))
  // a branch just made, with nothing in it yet: where the next copy will go
  if (h.Active && h.Versions.length && !heads.has(h.Active)) items.unshift({ version: null, branch: h.Active })

  // where a line can end: the version, or the nearest one shown before it
  const byId = new Map(h.Versions.map((v) => [v.Id, v]))
  const row = new Map(items.flatMap((it, i) => (it.version ? [[it.version.Id, i] as const] : [])))
  const shown = (id: string | null | undefined): number | undefined => {
    for (let v = id; v; v = byId.get(v)?.Parent) if (row.has(v)) return row.get(v)
    return undefined
  }

  // each branch, from its top row to the row it comes out of; columns are reused when they are free
  const spans = h.Branches.map((b) => {
    const own = items.flatMap((it, i) => (it.branch === b.Id ? [i] : []))
    return { b, own, from: shown(b.From) }
  }).filter((s) => s.own.length)
  const lanes = new Map<string, number>()
  const used: [number, number][][] = []
  for (const s of spans) {
    const top = s.own[0]
    const end = s.from ?? s.own[s.own.length - 1]
    let lane = s.b.Id === 'main' ? 0 : 1
    while (used[lane]?.some(([a, z]) => top <= z && a <= end)) lane++
    ;(used[lane] ??= []).push([top, end])
    lanes.set(s.b.Id, lane)
  }

  const lines: Line[] = []
  for (const s of spans) {
    const lane = lanes.get(s.b.Id)!
    const top = y(s.own[0])
    const low = y(s.own[s.own.length - 1])
    let d = `M${x(lane)} ${top}V${low}`
    if (s.from !== undefined) {
      const to = lanes.get(items[s.from].branch)!
      const e = y(s.from)
      d += `V${e - ROW * 0.75}C${x(lane)} ${e - ROW * 0.25} ${x(to)} ${e - ROW * 0.45} ${x(to)} ${e}`
    }
    lines.push({ d, color: color(lane) })
  }
  const active = !!h.Active && !heads.has(h.Active)
  return {
    lines,
    lanes: Math.max(1, used.length),
    rows: items.map((it) => ({
      version: it.version, branch: branch(it.branch), lane: lanes.get(it.branch) ?? 0,
      here: it.version ? it.version.Id === h.At && !active : true,
      head: !it.version || heads.get(it.branch) === it.version.Id
    }))
  }
}
