import type { Focus } from './types'

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`
  const units = ['KB', 'MB', 'GB']
  let v = n / 1024
  let i = 0
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024
    i++
  }
  return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`
}

export function formatDate(seconds: number): string {
  return new Date(seconds * 1000).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' })
}

export const KIND_LABEL: Record<string, string> = {
  pdf: 'PDF', code: 'Code', text: 'Text', html: 'HTML', image: 'Image',
  office: 'Doc', video: 'Video', media: 'Media', playlist: 'Playlist', other: 'File',
}

/** What to call an item: Markdown files made or kept here are pages. */
export function kindLabel(item: { kind: string; ext?: string | null }): string {
  if (item.kind === 'text' && (item.ext === 'md' || item.ext === 'markdown')) return 'Page'
  return KIND_LABEL[item.kind] ?? 'File'
}

/** 3723 -> "1:02:03", 95 -> "1:35". */
export function formatClock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = String(s % 60).padStart(2, '0')
  return h ? `${h}:${String(m).padStart(2, '0')}:${sec}` : `${m}:${sec}`
}

/** 3723 -> "1h 2m", 600 -> "10m". */
export function formatLength(seconds: number): string {
  const h = Math.floor(seconds / 3600)
  const m = Math.round((seconds % 3600) / 60)
  return h ? `${h}h ${m}m` : `${m}m`
}

/** "1:23", "1:02:03" or plain seconds ("90") -> seconds. Anything else gives null. */
export function parseClock(text: string): number | null {
  const t = text.trim()
  if (/^\d+$/.test(t)) return Number(t)
  const parts = t.split(':')
  if (parts.length < 2 || parts.length > 3 || parts.some((p) => !/^\d+$/.test(p))) return null
  const n = parts.map(Number)
  if (n.slice(1).some((x) => x > 59)) return null
  return n.reduce((total, x) => total * 60 + x, 0)
}

/** Text typed in a time field -> anchor. '' means no time; undefined means "not a valid time". */
export function timeToAnchor(text: string): string | null | undefined {
  if (!text.trim()) return null
  const s = parseClock(text)
  return s === null ? undefined : `t:${s}`
}

export function anchorToTime(anchor: string | null): string {
  return anchor?.startsWith('t:') ? formatClock(Number(anchor.slice(2))) : ''
}

/** "p:12" -> { page: 12 }, "t:90" -> { second: 90 }, "l:40" -> { line: 40 }. */
export function focusFromAnchor(anchor: string | null): Omit<Focus, 'nonce'> | undefined {
  const n = Number(anchor?.slice(2))
  if (!anchor || !Number.isFinite(n)) return undefined
  if (anchor.startsWith('p:')) return n > 0 ? { page: n } : undefined
  if (anchor.startsWith('t:')) return { second: n }
  if (anchor.startsWith('l:')) return n > 0 ? { line: n } : undefined
  return undefined
}
