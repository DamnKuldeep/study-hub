// Turns the current drawing into a file the user can keep: PNG, SVG, PDF or an editable .excalidraw file.
import { invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'

export type ExportKind = 'png' | 'svg' | 'pdf' | 'excalidraw'
export interface Scene { elements: readonly unknown[]; files: Record<string, unknown> }

const FILTERS: Record<ExportKind, { name: string; extensions: string[] }> = {
  png: { name: 'PNG image', extensions: ['png'] },
  svg: { name: 'SVG image', extensions: ['svg'] },
  pdf: { name: 'PDF document', extensions: ['pdf'] },
  excalidraw: { name: 'Excalidraw drawing', extensions: ['excalidraw'] },
}

const alive = (els: readonly unknown[]) => els.filter((e) => (e as { isDeleted?: boolean }).isDeleted !== true)

// Exports always use a light background so they look right on paper and in documents.
const APP_STATE = { exportBackground: true, viewBackgroundColor: '#ffffff', exportWithDarkMode: false, exportScale: 2 }

async function render(kind: ExportKind, scene: Scene): Promise<Blob> {
  const elements = alive(scene.elements)
  if (kind === 'excalidraw') {
    const doc = { type: 'excalidraw', version: 2, source: 'study-hub', elements, appState: { viewBackgroundColor: '#ffffff' }, files: scene.files }
    return new Blob([JSON.stringify(doc)], { type: 'application/json' })
  }
  const ex = await import('@excalidraw/excalidraw')
  const options = { elements, files: scene.files, appState: APP_STATE, exportPadding: 20 } as never
  if (kind === 'svg') {
    const svg = await ex.exportToSvg(options)
    return new Blob([new XMLSerializer().serializeToString(svg)], { type: 'image/svg+xml' })
  }
  const png = await ex.exportToBlob({ ...(options as object), mimeType: 'image/png' } as never)
  if (kind === 'png') return png

  // PDF: one page the size of the drawing, holding the image.
  const [{ jsPDF }, bitmap, dataUrl] = await Promise.all([import('jspdf'), createImageBitmap(png), toDataUrl(png)])
  const w = bitmap.width / 2
  const h = bitmap.height / 2
  const pdf = new jsPDF({ orientation: w >= h ? 'l' : 'p', unit: 'px', format: [w, h], hotfixes: ['px_scaling'] })
  pdf.addImage(dataUrl, 'PNG', 0, 0, w, h)
  return pdf.output('blob')
}

function toDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader()
    r.onload = () => resolve(String(r.result))
    r.onerror = () => reject(new Error('Could not read the image.'))
    r.readAsDataURL(blob)
  })
}

const safeName = (title: string) => (title.trim() || 'canvas').replace(/[^\p{L}\p{N} ._-]/gu, '').slice(0, 80) || 'canvas'

/** Ask where to save, then write the file. Returns the chosen path, or null if cancelled. */
export async function exportCanvas(kind: ExportKind, scene: Scene, title: string): Promise<string | null> {
  if (alive(scene.elements).length === 0) throw new Error('Nothing to export yet. Draw something first.')
  const blob = await render(kind, scene)
  const path = await save({ defaultPath: `${safeName(title)}.${FILTERS[kind].extensions[0]}`, filters: [FILTERS[kind]] })
  if (!path) return null
  const data = (await toDataUrl(blob)).split(',')[1]
  await invoke('save_export', { path, data })
  return path
}
