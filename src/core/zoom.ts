// Interface size: scales the whole window (like browser zoom) and remembers it.
import { getCurrentWebview } from '@tauri-apps/api/webview'

const KEY = 'study-hub-zoom'
export const ZOOM_STEPS = [0.9, 1, 1.1, 1.25, 1.5]

export const currentZoom = (): number => Number(localStorage.getItem(KEY)) || 1

export async function setZoom(factor: number): Promise<number> {
  const f = Math.min(2, Math.max(0.7, factor))
  localStorage.setItem(KEY, String(f))
  await getCurrentWebview().setZoom(f)
  return f
}

/** +1 = bigger, -1 = smaller, 0 = back to normal. */
export function stepZoom(dir: 1 | -1 | 0): Promise<number> {
  if (dir === 0) return setZoom(1)
  const i = ZOOM_STEPS.findIndex((z) => z >= currentZoom() - 0.001)
  const next = ZOOM_STEPS[Math.min(ZOOM_STEPS.length - 1, Math.max(0, (i < 0 ? 1 : i) + dir))]
  return setZoom(next)
}

export function initZoom() {
  if (currentZoom() !== 1) setZoom(currentZoom()).catch(() => {})
}
