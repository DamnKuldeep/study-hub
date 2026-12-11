import { parseSpec } from './chartSpec'
import { parseNet } from './NetworkView'
import { parseQuiz } from './Quiz'
import { WORKER } from './sketchWorker'

const SKETCH_LIMIT_MS = 4000

/** Run a sketch at several moments without showing it. Gives what went wrong, or null when it ran cleanly. */
function trySketch(code: string): Promise<string | null> {
  return new Promise((resolve) => {
    if (typeof OffscreenCanvas === 'undefined' || typeof Worker === 'undefined') return resolve(null)
    const url = URL.createObjectURL(new Blob([WORKER], { type: 'text/javascript' }))
    const worker = new Worker(url)
    const done = (r: string | null) => { clearTimeout(timer); worker.terminate(); URL.revokeObjectURL(url); resolve(r) }
    const timer = setTimeout(() => done('It ran for more than 4 seconds without finishing, so it probably contains an endless loop.'), SKETCH_LIMIT_MS)
    worker.onmessage = (e: MessageEvent<{ type: string; message?: string }>) => {
      if (e.data.type === 'dry-ok') done(null)
      else if (e.data.type === 'error') done(e.data.message ?? 'It failed.')
    }
    worker.onerror = (e) => done(e.message || 'It could not start.')
    const canvas = new OffscreenCanvas(700, 360)
    worker.postMessage({ type: 'start', canvas, W: 700, H: 360, dpr: 1, code, ink: '#222222', dry: true }, [canvas])
  })
}

/** Whether a block the AI wrote can be drawn. Gives the reason when it cannot, or null when it can. */
export async function checkVisual(kind: string, code: string): Promise<string | null> {
  try {
    switch (kind) {
      case 'chart': parseSpec(code); return null
      case 'quiz': parseQuiz(code); return null
      case 'network': parseNet(code); return null
      case 'mermaid': {
        const mermaid = (await import('mermaid')).default
        mermaid.initialize({ startOnLoad: false, securityLevel: 'strict' })
        await mermaid.parse(code)
        return null
      }
      case 'sketch': return code.trim() ? await trySketch(code) : 'The sketch is empty.'
      default: return null
    }
  } catch (e) {
    return String((e as Error).message ?? e).split('\n').slice(0, 4).join('\n')
  }
}
