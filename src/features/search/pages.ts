// Draws a PDF page as a picture when the AI asks to look at it (a scan, a figure, handwriting).
// The window already has a PDF reader, so the drawing is done here and handed back.
import { listen } from '@tauri-apps/api/event'
import { ipc } from '../../core/ipc'
import { vaultUrl } from '../../core/vault'
import type { PdfDoc } from '../pdf/pdfjs'

/** The longest side of a drawn page, in pixels. Big enough to read small print, small enough to send. */
const LONGEST = 1700

let started = false
let cached: { item: string; doc: PdfDoc } | null = null

async function documentFor(item: string): Promise<PdfDoc> {
  if (cached?.item === item) return cached.doc
  const old = cached
  cached = null
  old?.doc.loadingTask.destroy().catch(() => {})
  const it = await ipc.getItem(item)
  if (!it.blob_hash) throw new Error('This file has no PDF to draw.')
  const { openPdf } = await import('../pdf/pdfjs')
  const doc = await openPdf(vaultUrl(it.blob_hash, it.ext ?? 'pdf'))
  cached = { item, doc }
  return doc
}

export async function drawPage(item: string, pageNumber: number): Promise<string> {
  const doc = await documentFor(item)
  if (pageNumber < 1 || pageNumber > doc.numPages) throw new Error(`There is no page ${pageNumber}; the PDF has ${doc.numPages}.`)
  const page = await doc.getPage(pageNumber)
  try {
    const base = page.getViewport({ scale: 1 })
    const scale = Math.min(3, LONGEST / Math.max(base.width, base.height))
    const viewport = page.getViewport({ scale })
    const canvas = document.createElement('canvas')
    canvas.width = Math.ceil(viewport.width)
    canvas.height = Math.ceil(viewport.height)
    await page.render({ canvas, viewport }).promise
    return canvas.toDataURL('image/jpeg', 0.85)
  } finally {
    page.cleanup()
  }
}

/** Answer the app's requests to draw pages. Safe to call more than once. */
export function startPageRenderer() {
  if (started) return
  started = true
  listen<{ id: string; item: string; page: number }>('render-page', async (e) => {
    const { id, item, page } = e.payload
    try {
      await ipc.aiDeliverPage(id, await drawPage(item, page))
    } catch (err) {
      await ipc.aiDeliverPage(id, `Page ${page} could not be drawn: ${err instanceof Error ? err.message : String(err)}`).catch(() => {})
    }
  })
}
