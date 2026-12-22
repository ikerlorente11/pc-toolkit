const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
export const time = (iso: string) => new Date(iso).toLocaleTimeString('es-ES', { hour: 'numeric', minute: '2-digit' })
export function date(iso: string): string {
  const d = new Date(iso)
  const days = Math.round((day(new Date()) - day(d)) / 864e5)
  if (days === 0) return 'Hoy'
  if (days === 1) return 'Ayer'
  return d.toLocaleDateString('es-ES', { day: 'numeric', month: 'short', year: d.getFullYear() === new Date().getFullYear() ? undefined : 'numeric' })
}
export const when = (iso: string) => `${date(iso)}, ${time(iso)}`
export function size(b: number): string {
  const n = (v: number) => v.toLocaleString('es-ES', { maximumFractionDigits: 1 })
  return b >= 2 ** 30 ? `${n(b / 2 ** 30)} GB` : b >= 2 ** 20 ? `${n(b / 2 ** 20)} MB` : `${Math.ceil(b / 1024)} KB`
}
export const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`
export const fold = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase()

/** The tags offered, with their colour (a hue). Any other text is a tag too, in grey. */
export const TAGS: Record<string, number> = {
  'Historia terminada': 215, Terminado: 150, '100 %': 45, 'Antes del jefe': 0, 'Punto de no retorno': 25, 'Final alternativo': 285, 'Nueva partida +': 185
}
export const tagStyle = (t: string) => (t in TAGS ? { '--h': TAGS[t], '--s': '65%' } : { '--h': 220, '--s': '8%' })
