/** Windows or Linux (the Steam Deck): what the texts call things, and how paths are written. */
export const linux = /Linux/.test(navigator.userAgent)
export const sep = linux ? '/' : '\\'
/** the folder something is in */
export const folderOf = (path: string) => path.split(sep).slice(0, -1).join(sep)
