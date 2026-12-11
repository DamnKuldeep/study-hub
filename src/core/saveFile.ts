// Ask where to save, then write a file the app made (a page, an annotated PDF) to that place.
import { invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'

/** A file name that is safe on Windows, macOS and Linux. */
export function safeName(title: string, fallback = 'Untitled'): string {
  const cleaned = title.trim().replace(/[\\/:*?"<>|\u0000-\u001f]/g, '').replace(/\s+/g, ' ').replace(/^\.+/, '').slice(0, 80).trim()
  return cleaned || fallback
}

function toBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader()
    r.onload = () => resolve(String(r.result).split(',')[1] ?? '')
    r.onerror = () => reject(new Error('Could not prepare the file.'))
    r.readAsDataURL(blob)
  })
}

/** Ask where to save a file. Returns the chosen path, or null when the dialog was cancelled. */
export function pickSavePath(name: string, filter: { name: string; ext: string }): Promise<string | null> {
  return save({ defaultPath: `${safeName(name)}.${filter.ext}`, filters: [{ name: filter.name, extensions: [filter.ext] }] })
}

/** Returns the chosen path, or null when the dialog was cancelled. */
export async function saveBlob(blob: Blob, name: string, filter: { name: string; ext: string }): Promise<string | null> {
  const path = await pickSavePath(name, filter)
  if (!path) return null
  await invoke('save_export', { path, data: await toBase64(blob) })
  return path
}
