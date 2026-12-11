import { ipc } from '../../core/ipc'
import { vaultUrl } from '../../core/vault'

let running = false

/**
 * Read the text out of PDFs that aren't searchable yet, one at a time in the background.
 * Safe to call whenever: it does nothing when there is nothing to do or it is already running.
 */
export async function indexPending(): Promise<void> {
  if (running) return
  running = true
  try {
    const todo = await ipc.unindexedPdfs()
    if (todo.length === 0) return
    const { openPdf } = await import('../pdf/pdfjs')
    for (const item of todo) {
      if (!item.blob_hash) continue
      const pages: [number, string][] = []
      try {
        const doc = await openPdf(vaultUrl(item.blob_hash, item.ext ?? 'pdf'))
        for (let n = 1; n <= doc.numPages; n++) {
          const page = await doc.getPage(n)
          const content = await page.getTextContent()
          pages.push([n, content.items.map((i) => ('str' in i ? i.str : '')).join(' ')])
          page.cleanup()
          if (n % 10 === 0) await new Promise((r) => setTimeout(r, 0)) // let the screen breathe
        }
        await doc.loadingTask.destroy()
      } catch {
        // A damaged or locked PDF is recorded as having no text, so it isn't retried every time.
      }
      await ipc.indexDocument(item.id, pages).then(() => window.dispatchEvent(new CustomEvent('study-hub:indexed', { detail: item.id }))).catch(() => {})
    }
  } finally {
    running = false
  }
}
