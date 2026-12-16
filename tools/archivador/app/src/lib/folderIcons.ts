/**
 * The icons a folder can wear in El Archivador: the same set, in the same words, on the web (aspecto extension),
 * the desktop app (pc-toolkit/tools/archivador) and the Android app. Keep the three copies of this file equal.
 *
 * The choice lives on the folder itself in the cloud, as a WebDAV property, so every device and everyone who sees
 * the folder (a shared space too) sees the same icon, and it goes with the folder when it is renamed or moved:
 *   PROPPATCH <folder>  set    <a:icon xmlns:a="http://elarchivador.pistation.dev/ns">music</a:icon>
 *                       remove <a:icon/>  (back to the plain folder)
 *   PROPFIND asks for  <a:icon/>  next to the rest; an empty or unknown value is the plain folder.
 */
export const ICON_NS = 'http://elarchivador.pistation.dev/ns'
export const ICON_PROP = 'icon'

export interface FolderIcon {
  id: string
  label: string
  /** its colour, the same on light and dark themes: the icon's line, and a soft tint of it behind */
  color: string
  /** 24×24, stroke-drawn (stroke="currentColor", no fill), like the app's other icons */
  paths: string
}

export const FOLDER_ICONS: FolderIcon[] = [
  { id: 'documents', label: 'Documentos', color: '#4f86e8', paths: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/><path d="M9 13h6"/><path d="M9 17h4"/>' },
  { id: 'images', label: 'Imágenes', color: '#2fae7d', paths: '<rect x="3" y="3" width="18" height="18" rx="2.5"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.1-3.1a2 2 0 0 0-2.8 0L6 21"/>' },
  { id: 'camera', label: 'Cámara', color: '#6574ea', paths: '<path d="M14.5 4h-5L7.5 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3.5z"/><circle cx="12" cy="13" r="3.5"/>' },
  { id: 'videos', label: 'Vídeos', color: '#e25555', paths: '<rect x="2" y="4" width="20" height="16" rx="2.5"/><path d="M7 4v16"/><path d="M17 4v16"/><path d="M2 9h5"/><path d="M2 15h5"/><path d="M17 9h5"/><path d="M17 15h5"/>' },
  { id: 'music', label: 'Música', color: '#e0569a', paths: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>' },
  { id: 'audio', label: 'Audios', color: '#f08c3a', paths: '<rect x="9" y="2" width="6" height="12" rx="3"/><path d="M19 10v1a7 7 0 0 1-14 0v-1"/><path d="M12 18v4"/>' },
  { id: 'reading', label: 'Lectura', color: '#9466e0', paths: '<path d="M2 4h6a4 4 0 0 1 4 4v13a3 3 0 0 0-3-3H2z"/><path d="M22 4h-6a4 4 0 0 0-4 4v13a3 3 0 0 1 3-3h7z"/>' },
  { id: 'downloads', label: 'Descargas', color: '#2ea3c7', paths: '<path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/>' },
  { id: 'work', label: 'Trabajo', color: '#a07c52', paths: '<rect x="2" y="7" width="20" height="14" rx="2.5"/><path d="M16 7V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v2"/><path d="M2 13h20"/>' },
  { id: 'studies', label: 'Estudios', color: '#4f9a3f', paths: '<path d="M22 10 12 5 2 10l10 5z"/><path d="M6 12v5c3 2 9 2 12 0v-5"/><path d="M22 10v6"/>' },
  { id: 'projects', label: 'Proyectos', color: '#d9a62e', paths: '<path d="M9 18h6"/><path d="M10 21h4"/><path d="M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z"/>' },
  { id: 'home', label: 'Casa', color: '#d4843c', paths: '<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V20a1 1 0 0 0 1 1h4v-6h4v6h4a1 1 0 0 0 1-1V9.5"/>' },
  { id: 'bills', label: 'Facturas', color: '#2b9a78', paths: '<path d="M6 2h12v20l-3-2-3 2-3-2-3 2z"/><path d="M9 7h6"/><path d="M9 11h6"/><path d="M9 15h4"/>' },
  { id: 'family', label: 'Familia', color: '#e06f93', paths: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0 1 13 0"/><path d="M16 4.5a3.5 3.5 0 0 1 0 7"/><path d="M18 14.2a6.5 6.5 0 0 1 3.5 5.8"/>' },
  { id: 'health', label: 'Salud', color: '#e05050', paths: '<path d="M12 20s-8-4.6-8-10.5A4.5 4.5 0 0 1 12 7a4.5 4.5 0 0 1 8 2.5C20 15.4 12 20 12 20z"/>' },
  { id: 'travel', label: 'Viajes', color: '#3b8fe0', paths: '<path d="M9 4 3 6v14l6-2 6 2 6-2V4l-6 2z"/><path d="M9 4v14"/><path d="M15 6v14"/>' },
  { id: 'games', label: 'Juegos', color: '#b065d0', paths: '<rect x="2" y="7" width="20" height="11" rx="5"/><path d="M7 11v3"/><path d="M5.5 12.5h3"/><path d="M15.5 11.5h.01"/><path d="M17.5 13.8h.01"/>' },
  { id: 'code', label: 'Código', color: '#6b7a90', paths: '<path d="m8 7-5 5 5 5"/><path d="m16 7 5 5-5 5"/><path d="m14 4-4 16"/>' },
  { id: 'favorites', label: 'Favoritos', color: '#e3b02c', paths: '<path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1.1 6.2L12 17.3l-5.6 2.9 1.1-6.2L3 9.6l6.2-.9z"/>' },
  { id: 'archive', label: 'Archivo', color: '#7f8796', paths: '<rect x="2" y="3" width="20" height="5" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"/><path d="M10 12h4"/>' },
]

const BY_ID = new Map(FOLDER_ICONS.map((i) => [i.id, i]))

/** The icon a folder wears, or null for the plain folder (no value, or one this version does not know). */
export function folderIcon(id: string | null | undefined): FolderIcon | null {
  return (id && BY_ID.get(id.trim())) || null
}

/** A soft tint of an icon's colour, for the square behind it. */
export function tint(color: string, alpha = 0.16): string {
  const n = parseInt(color.slice(1), 16)
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`
}

/** The colours of the square a folder's icon sits in (nothing for the plain folder: the page's own). */
export function thumbStyle(id: string | null | undefined): Record<string, string> | undefined {
  const i = folderIcon(id)
  return i ? { color: i.color, background: tint(i.color) } : undefined
}
