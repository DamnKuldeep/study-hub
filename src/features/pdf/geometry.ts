import type { Annotation, HighlightData, InkData, TextData } from '../../core/types'

export type Rect = [number, number, number, number]
type Point = [number, number]

export const PALETTE = ['#ffd54a', '#66bb6a', '#42a5f5', '#ef5fa7', '#ff9800', '#e53935']
export const TEXT_SIZE = 0.02
export const PEN_WIDTHS = [
  { label: 'Thin', value: 0.0025 },
  { label: 'Medium', value: 0.005 },
  { label: 'Thick', value: 0.01 },
]

export function parse<T>(a: Annotation): T {
  try {
    return JSON.parse(a.data) as T
  } catch {
    return (a.kind === 'ink' ? { points: [], width: 0.005 } : a.kind === 'text' ? { x: 0, y: 0, w: 0, h: 0, size: TEXT_SIZE, text: '' } : { rects: [], text: '' }) as T
  }
}

/** Line rectangles of a text selection, as fractions of the page. Nested duplicates are dropped. */
export function rectsFromRange(range: Range, page: DOMRect): Rect[] {
  const raw = Array.from(range.getClientRects()).filter((r) => r.width > 1 && r.height > 1)
  const kept = raw.filter((r, i) =>
    !raw.some((o, j) => j !== i && o.left <= r.left + 1 && o.right >= r.right - 1 && o.top <= r.top + 1 && o.bottom >= r.bottom - 1 && (o.width > r.width || o.height > r.height || j < i)),
  )
  return tidyRects(kept.map((r): Rect => [(r.left - page.left) / page.width, (r.top - page.top) / page.height, r.width / page.width, r.height / page.height]))
}

/**
 * Make a selection look like a marker pen: pieces on the same line get one common height and
 * touching pieces join into a single bar, so the highlight has no gaps or ragged edges.
 */
export function tidyRects(rects: Rect[]): Rect[] {
  const lines: Rect[][] = []
  for (const r of [...rects].sort((a, b) => a[1] + a[3] / 2 - (b[1] + b[3] / 2))) {
    const mid = r[1] + r[3] / 2
    const line = lines.find((l) => Math.abs(l[0][1] + l[0][3] / 2 - mid) < Math.min(l[0][3], r[3]) * 0.5)
    if (line) line.push(r)
    else lines.push([r])
  }
  const out: Rect[] = []
  for (const line of lines) {
    const top = Math.min(...line.map((r) => r[1]))
    const bottom = Math.max(...line.map((r) => r[1] + r[3]))
    const gap = (bottom - top) * 0.5
    let cur: [number, number] | null = null // [left, right]
    for (const r of [...line].sort((a, b) => a[0] - b[0])) {
      if (cur && r[0] <= cur[1] + gap) cur[1] = Math.max(cur[1], r[0] + r[2])
      else {
        if (cur) out.push([cur[0], top, cur[1] - cur[0], bottom - top])
        cur = [r[0], r[0] + r[2]]
      }
    }
    if (cur) out.push([cur[0], top, cur[1] - cur[0], bottom - top])
  }
  return out
}

/** A smooth SVG path through the points (quadratic curves between midpoints). */
export function smoothPath(points: Point[], w: number, h: number): string {
  const p = points.map(([x, y]) => [x * w, y * h] as Point)
  if (p.length === 0) return ''
  if (p.length < 3) return p.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join(' ') + (p.length === 1 ? ` L${p[0][0].toFixed(1)} ${p[0][1].toFixed(1)}` : '')
  let d = `M${p[0][0].toFixed(1)} ${p[0][1].toFixed(1)}`
  for (let i = 1; i < p.length - 1; i++) {
    const mx = (p[i][0] + p[i + 1][0]) / 2
    const my = (p[i][1] + p[i + 1][1]) / 2
    d += ` Q${p[i][0].toFixed(1)} ${p[i][1].toFixed(1)} ${mx.toFixed(1)} ${my.toFixed(1)}`
  }
  const last = p[p.length - 1]
  return `${d} L${last[0].toFixed(1)} ${last[1].toFixed(1)}`
}

function distToSegment(p: Point, a: Point, b: Point): number {
  const dx = b[0] - a[0]
  const dy = b[1] - a[1]
  const len2 = dx * dx + dy * dy
  const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2))
  return Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy))
}

/** Thin out a stroke (Ramer–Douglas–Peucker) so it stores compactly but still looks smooth. */
export function simplify(points: Point[], eps = 0.0008): Point[] {
  if (points.length < 3) return points
  let far = 0
  let at = 0
  for (let i = 1; i < points.length - 1; i++) {
    const d = distToSegment(points[i], points[0], points[points.length - 1])
    if (d > far) { far = d; at = i }
  }
  if (far <= eps) return [points[0], points[points.length - 1]]
  return [...simplify(points.slice(0, at + 1), eps).slice(0, -1), ...simplify(points.slice(at), eps)]
}

/** Which mark is under (x, y)? Both are page fractions; `aspect` is page height / width. The newest wins. */
export function hitTest(marks: Annotation[], x: number, y: number, aspect: number): Annotation | undefined {
  for (const m of [...marks].reverse()) {
    if (m.kind === 'highlight') {
      const { rects } = parse<HighlightData>(m)
      if (rects.some(([rx, ry, rw, rh]) => x >= rx && x <= rx + rw && y >= ry && y <= ry + rh)) return m
    } else if (m.kind === 'text') {
      const { x: tx, y: ty, w, h } = parse<TextData>(m)
      if (x >= tx && x <= tx + w && y >= ty && y <= ty + h) return m
    } else {
      const { points, width } = parse<InkData>(m)
      const reach = Math.max(width, 0.006)
      // Compare in page-width units so the tolerance is the same in both directions.
      const p: Point = [x, y * aspect]
      const scaled = points.map((q): Point => [q[0], q[1] * aspect])
      if (scaled.some((q, i) => (i === 0 ? Math.hypot(p[0] - q[0], p[1] - q[1]) : distToSegment(p, scaled[i - 1], q)) <= reach)) return m
    }
  }
  return undefined
}

/** Size of a text mark's box, as page fractions, from its text. (`aspect` is page height / width.) */
export function textBox(text: string, size: number, aspect: number): { w: number; h: number } {
  const lines = text.split('\n')
  const longest = Math.max(1, ...lines.map((l) => l.length))
  return { w: longest * size * 0.56 + 0.01, h: (lines.length * size * 1.3 + 0.006) / aspect }
}
