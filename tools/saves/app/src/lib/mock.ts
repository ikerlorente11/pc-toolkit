/** Made-up games for `pnpm dev` in a browser, without the tool. */
import type { Game, History, Library } from './api'

const ago = (h: number) => new Date(Date.now() - h * 36e5).toISOString()
const game = (Name: string, Platform: string, i: number, Tags: string[] = [], Kind: 'game' | 'system' = 'game'): Game => ({
  Key: Name, Name, System: ['Steam', 'Epic Games'].includes(Platform) ? 'steam' : `emu|${Platform}`, Label: Platform, Platform, Kind,
  History: `${i.toString(16).padStart(20, '0')}.json`, Dirs: ['C:\\Partidas'], Count: 6 + i, Last: ago(i * 7), Bytes: 3e6 * (i + 1), Path: 'E:\\x', Branches: i === 0 ? 3 : 1, Tags
})
const games = [
  game('Hollow Knight: Silksong', 'Steam', 0, ['Antes del jefe']), game('Balatro', 'Steam', 1), game('Stardew Valley', 'Steam', 2, ['Terminado', '100 %']),
  game('Celeste', 'Steam', 3, ['Historia terminada']), game('Nine Sols', 'Steam', 4), game('Voidwrought', 'Epic Games', 5), game('Mario Kart World', 'Switch 2', 6),
  game('The Legend of Zelda: Ocarina of Time', 'Switch 2', 7), game('Perfiles de usuario', 'Switch 2', 8, [], 'system'), game('Tarjeta de memoria Mcd001', 'PS2', 9), game('God of War III Remastered', 'PS4', 10)
]
const v = (Id: string, h: number, Parent: string | null, Branch: string, Name = '', Tags: string[] = [], Note = '', Protected = false) =>
  ({ Id, When: ago(h), Bytes: 4e5 + h * 2000, Parent, Branch, Name, Tags, Note, Protected, Locked: false })
const history: History = {
  At: 'i', Active: 'main',
  Branches: [{ Id: 'main', Name: 'Principal', From: null }, { Id: 'b1', Name: 'Final malo', From: 'c' }, { Id: 'b2', Name: 'Sin morir', From: 'e' }],
  Versions: [
    v('i', 1, 'h', 'main', 'Antes de la Gran Madre', ['Antes del jefe'], 'Con 9 máscaras y la aguja mejorada.'), v('h', 3, 'f', 'main'), v('g', 20, 'd', 'b1', '', ['Final alternativo']),
    v('f', 22, 'e', 'main'), v('j', 24, 'e', 'b2'), v('d', 26, 'c', 'b1'), v('e', 46, 'c', 'main'), v('c', 50, 'b', 'main', 'Llegada a la Ciudadela', [], '', true), v('b', 70, 'a', 'main'), v('a', 96, null, 'main', 'Empieza la aventura')
  ]
}
export function answer(cmd: string, args?: Record<string, unknown>): unknown {
  if (cmd === 'library') return { error: null, games, apart: { Balatro: { Device: 'steamdeck', Path: 'E:\\x\\Equipos\\steamdeck', Version: 'z', When: ago(2), Mine: 'i' } }, lastScan: ago(0.2), ignored: [], off: [] } satisfies Library
  // (one played in another device too)
  if (cmd === 'history') return args?.file !== games[1].History ? history : {
    ...history, Versions: [{ ...v('steamdeck|z', 2, null, 'main', '', [], 'Con el mando.'), Device: 'steamdeck', Store: 'E:\\x\\Equipos\\steamdeck', Version: 'z' }, ...history.Versions.map((x, i) => ({ ...x, Device: i % 3 ? 'IKER' : 'steamdeck' }))]
      .sort((a, b) => b.When.localeCompare(a.When))
  }
  if (cmd === 'settings') return {
    folder: 'E:\\Partidas guardadas', versions: 50, interval: 30, emuFolders: [], custom: [{ Name: 'Mi juego', Path: 'D:\\Juegos\\Mi juego\\saves' }], autostart: true, managed: false, version: '0.1.0',
    systems: [
      { Id: 'steam', Name: 'Steam', Kind: 'store', Detail: 'C:\\Program Files (x86)\\Steam' }, { Id: 'epic', Name: 'Epic Games', Kind: 'store', Detail: 'C:\\Program Files\\Epic Games' },
      { Id: 'emu|PS2', Name: 'PCSX2', Console: 'PS2', Kind: 'emulator', Detail: 'G:\\Emuladores\\PS2\\PCSX2' }, { Id: 'emu|Switch 2', Name: 'Eglantine', Console: 'Switch 2', Kind: 'emulator', Detail: 'G:\\Emuladores\\Switch2\\Eglantine' }
    ]
  }
  if (cmd === 'known_titles') return ['Astro Bot', 'Donkey Kong Bananza']
  if (cmd === 'cover') return ({ Balatro: '2379780', Celeste: '504230', 'Stardew Valley': '413150', 'Nine Sols': '1809540' } as Record<string, string>)[args!.name as string]?.replace(/.*/, (id) => id && `https://shared.steamstatic.com/store_item_assets/steam/apps/${id}/library_600x900.jpg`) ?? null
  return null
}
