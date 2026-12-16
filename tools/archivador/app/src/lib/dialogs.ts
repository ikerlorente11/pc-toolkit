import { reactive } from 'vue'

/**
 * The app's own dialogs, in its look (no Windows dialogs): a question with two buttons, and a picker of this PC's
 * files or folders. Each is asked with a promise, and drawn once by App.vue (`Dialogs.vue`).
 */

export interface ConfirmOptions { title: string; text: string; ok: string; cancel?: string; danger?: boolean }
export interface IconOptions { title: string; current?: string }
export interface PickOptions { mode: 'folder' | 'files'; title: string; subtitle?: string; ok?: string; start?: string | null }

export const dialogs = reactive({
  confirm: null as (ConfirmOptions & { done: (ok: boolean) => void }) | null,
  pick: null as (PickOptions & { done: (paths: string[] | null) => void }) | null,
  icon: null as (IconOptions & { done: (id: string | null) => void }) | null,
})

export function confirm(o: ConfirmOptions): Promise<boolean> {
  dialogs.confirm?.done(false)
  return new Promise((resolve) => {
    dialogs.confirm = { ...o, done: (ok) => { dialogs.confirm = null; resolve(ok) } }
  })
}

/** Folders (one, `mode: 'folder'`) or files and folders (`mode: 'files'`) of this PC; null if closed. */
export function pickLocal(o: PickOptions): Promise<string[] | null> {
  dialogs.pick?.done(null)
  return new Promise((resolve) => {
    dialogs.pick = { ...o, done: (paths) => { dialogs.pick = null; resolve(paths) } }
  })
}

/** A folder's icon (an id of folderIcons.ts), '' for the plain folder; null if closed. */
export function pickIcon(o: IconOptions): Promise<string | null> {
  dialogs.icon?.done(null)
  return new Promise((resolve) => {
    dialogs.icon = { ...o, done: (id) => { dialogs.icon = null; resolve(id) } }
  })
}
