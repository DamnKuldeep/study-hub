// Mermaid diagrams that Excalidraw cannot turn into shapes (class diagrams, pie charts, mind maps, Gantt charts,
// timelines …) arrive as one picture. This reads the drawing's SVG and rebuilds it from shapes, lines and text
// that can be selected, moved, recoloured and edited like anything else on the canvas.
import { CaptureUpdateAction, convertToExcalidrawElements } from '@excalidraw/excalidraw'

/** More than this many parts and the picture is kept as it is, so the canvas stays quick. */
const MAX_PARTS = 1500
const NO_PAINT = new Set(['none', '', 'transparent'])
const SKIP_INSIDE = 'defs, marker, clipPath, mask, symbol, style, title, desc, pattern'

type Skeleton = Record<string, unknown> & { type: string }
interface Box { x: number; y: number; width: number; height: number }
interface Shape { id: string; area: number; l: number; t: number; r: number; b: number; group?: string }

export function isMermaidSvg(svg: string): boolean {
  const head = svg.slice(0, 1500)
  return /aria-roledescription=/.test(head) || /id="mermaid/.test(head) || /class="[^"]*mermaid/.test(head) || /<svg[^>]*mermaid/i.test(head)
}

export function svgFromDataUrl(url: string): string | null {
  const m = /^data:image\/svg\+xml(;[^,]*)?,(.*)$/s.exec(url)
  if (!m) return null
  try {
    return m[1]?.includes('base64') ? new TextDecoder().decode(Uint8Array.from(atob(m[2]), (c) => c.charCodeAt(0))) : decodeURIComponent(m[2])
  } catch { return null }
}

/** "rgb(12, 34, 56)" or "rgba(…)" as a hex colour; undefined when it paints nothing. */
export function toColor(css: string, opacity = 1): string | undefined {
  const v = css.trim().toLowerCase()
  if (NO_PAINT.has(v) || v.startsWith('url(')) return undefined
  const m = /^rgba?\(\s*([\d.]+)[ ,]+([\d.]+)[ ,]+([\d.]+)(?:[ ,/]+([\d.]+%?))?\s*\)$/.exec(v)
  if (!m) return v.startsWith('#') ? v : undefined
  let alpha = m[4] === undefined ? 1 : m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4])
  alpha *= opacity
  if (alpha < 0.05) return undefined
  const hex = [m[1], m[2], m[3]].map((n) => Math.round(parseFloat(n)).toString(16).padStart(2, '0')).join('')
  return `#${hex}`
}

/** Keep the points that matter: a straight run becomes one segment, corners stay. */
export function simplify(points: [number, number][], eps: number): [number, number][] {
  if (points.length < 3) return points
  const [ax, ay] = points[0]
  const [bx, by] = points[points.length - 1]
  const dx = bx - ax, dy = by - ay
  const len = Math.hypot(dx, dy)
  let far = -1, worst = 0
  for (let i = 1; i < points.length - 1; i++) {
    const [px, py] = points[i]
    const d = len === 0 ? Math.hypot(px - ax, py - ay) : Math.abs(dy * px - dx * py + bx * ay - by * ax) / len
    if (d > worst) { worst = d; far = i }
  }
  if (worst <= eps) return [points[0], points[points.length - 1]]
  const left = simplify(points.slice(0, far + 1), eps)
  const right = simplify(points.slice(far), eps)
  return [...left.slice(0, -1), ...right]
}

function cleanSvg(text: string): SVGSVGElement | null {
  const doc = new DOMParser().parseFromString(text, 'image/svg+xml')
  const svg = doc.documentElement
  if (!svg || svg.nodeName.toLowerCase() !== 'svg' || doc.querySelector('parsererror')) return null
  doc.querySelectorAll('script, iframe, object, embed').forEach((n) => n.remove())
  doc.querySelectorAll('*').forEach((n) => {
    for (const a of Array.from(n.attributes)) {
      if (a.name.toLowerCase().startsWith('on')) n.removeAttribute(a.name)
      else if ((a.name === 'href' || a.name === 'xlink:href') && /^\s*javascript:/i.test(a.value)) n.removeAttribute(a.name)
    }
  })
  return document.importNode(svg, true) as unknown as SVGSVGElement
}

const px = (v: string, fallback: number) => (Number.isFinite(parseFloat(v)) ? parseFloat(v) : fallback)

/** Turn the SVG into canvas elements, placed and scaled to fill `box` (where the picture was). */
export function svgToSkeleton(svgText: string, box: Box): Skeleton[] | null {
  const svg = cleanSvg(svgText)
  if (!svg) return null
  const vb = svg.viewBox.baseVal
  const w = vb && vb.width > 0 ? vb.width : px(svg.getAttribute('width') ?? '', box.width)
  const h = vb && vb.height > 0 ? vb.height : px(svg.getAttribute('height') ?? '', box.height)
  svg.setAttribute('width', String(w))
  svg.setAttribute('height', String(h))
  svg.style.maxWidth = 'none'
  const host = document.createElement('div')
  host.style.cssText = `position:fixed;left:-100000px;top:0;width:${w}px;height:${h}px;pointer-events:none;overflow:hidden;`
  host.appendChild(svg)
  document.body.appendChild(host)
  try {
    const root = svg.getBoundingClientRect()
    if (root.width < 1 || root.height < 1) return null
    const s = box.width / root.width
    const X = (cx: number) => box.x + (cx - root.left) * s
    const Y = (cy: number) => box.y + (cy - root.top) * s
    const out: Skeleton[] = []
    const shapes: Shape[] = []
    let n = 0

    const addShape = (sk: Skeleton, l: number, t: number, r: number, b: number, closed: boolean) => {
      const id = `m${++n}`
      sk.id = id
      out.push(sk)
      if (closed) shapes.push({ id, area: Math.max(1, (r - l) * (b - t)), l, t, r, b })
    }
    const addText = (text: string, rect: DOMRect, size: number, color: string | undefined, align: string) => {
      const t = text.replace(/[ \t]+/g, ' ').split('\n').map((l) => l.trim()).filter(Boolean).join('\n')
      if (!t) return
      const sk: Skeleton = { type: 'text', id: `t${++n}`, text: t, x: X(rect.left), y: Y(rect.top), fontSize: Math.max(8, Math.round(size * s)), fontFamily: 2, strokeColor: color ?? '#1e1e1e', textAlign: align }
      sk.cx = X(rect.left + rect.width / 2)
      sk.cy = Y(rect.top + rect.height / 2)
      out.push(sk)
    }

    for (const el of Array.from(svg.querySelectorAll('*'))) {
      if (out.length > MAX_PARTS) return null
      if (el.closest(SKIP_INSIDE)) continue
      const tag = el.tagName.toLowerCase()
      const cs = getComputedStyle(el)
      if (cs.display === 'none' || cs.visibility === 'hidden' || cs.opacity === '0') continue
      const opacity = parseFloat(cs.opacity) || 1
      const fill = toColor(cs.fill, opacity * (parseFloat(cs.fillOpacity) || 1))
      const stroke = toColor(cs.stroke, opacity * (parseFloat(cs.strokeOpacity) || 1))
      const strokeWidth = Math.max(1, Math.round(px(cs.strokeWidth, 1) * s))
      const dashed = cs.strokeDasharray && cs.strokeDasharray !== 'none'
      const look = { strokeColor: stroke ?? '#1e1e1e', backgroundColor: fill ?? 'transparent', fillStyle: 'solid', strokeWidth, roughness: 0, strokeStyle: dashed ? 'dashed' : 'solid', opacity: 100 }

      if (tag === 'foreignobject') {
        // labels written as HTML
        const inner = el.firstElementChild as HTMLElement | null
        if (!inner) continue
        if (el.closest('foreignObject') !== el) continue
        const range = document.createRange()
        range.selectNodeContents(inner)
        const r = range.getBoundingClientRect()
        const text = (inner as HTMLElement).innerText ?? inner.textContent ?? ''
        if (r.width < 1 || !text.trim()) continue
        const ics = getComputedStyle(inner)
        addText(text, r, px(ics.fontSize, 16), toColor(ics.color), ics.textAlign === 'right' || ics.textAlign === 'end' ? 'right' : ics.textAlign === 'left' || ics.textAlign === 'start' ? 'left' : 'center')
        continue
      }
      if (el.closest('foreignObject')) continue

      if (tag === 'text') {
        const r = el.getBoundingClientRect()
        if (r.width < 1) continue
        const spans = Array.from(el.querySelectorAll('tspan'))
        let text = el.textContent ?? ''
        if (spans.length > 1) {
          const lines: { top: number; text: string }[] = []
          for (const sp of spans) {
            const top = Math.round(sp.getBoundingClientRect().top / 2)
            const last = lines[lines.length - 1]
            if (last && last.top === top) last.text += sp.textContent ?? ''
            else lines.push({ top, text: sp.textContent ?? '' })
          }
          text = lines.map((l) => l.text).join('\n')
        }
        const anchor = cs.textAnchor
        addText(text, r, px(cs.fontSize, 16), fill, anchor === 'middle' ? 'center' : anchor === 'end' ? 'right' : 'left')
        continue
      }

      if (tag === 'rect' || tag === 'circle' || tag === 'ellipse') {
        if (!fill && !stroke) continue
        const r = el.getBoundingClientRect()
        if (r.width < 1 && r.height < 1) continue
        const rx = px(el.getAttribute('rx') ?? '', 0)
        const sk: Skeleton = { type: tag === 'rect' ? 'rectangle' : 'ellipse', x: X(r.left), y: Y(r.top), width: r.width * s, height: r.height * s, ...look }
        if (tag === 'rect' && rx > 0) sk.roundness = { type: 3 }
        addShape(sk, X(r.left), Y(r.top), X(r.right), Y(r.bottom), true)
        continue
      }

      if (tag === 'path' || tag === 'line' || tag === 'polyline' || tag === 'polygon') {
        const g = el as unknown as SVGGeometryElement
        const ctm = (el as unknown as SVGGraphicsElement).getScreenCTM()
        if (typeof g.getTotalLength !== 'function' || !ctm) continue
        if (!fill && !stroke) continue
        let len = 0
        try { len = g.getTotalLength() } catch { continue }
        if (!Number.isFinite(len) || len < 0.5) continue
        const steps = Math.min(400, Math.max(2, Math.ceil(len / 1.5)))
        const pts: [number, number][] = []
        for (let i = 0; i <= steps; i++) {
          const p = g.getPointAtLength((len * i) / steps)
          const q = new DOMPoint(p.x, p.y).matrixTransform(ctm)
          pts.push([X(q.x), Y(q.y)])
        }
        const d = el.getAttribute('d') ?? ''
        const closed = tag === 'polygon' || /z\s*$/i.test(d.trim())
        const line = simplify(pts, Math.max(0.4, 0.6 * s))
        if (line.length < 2) continue
        const [ox, oy] = line[0]
        const points = line.map(([x, y]) => [x - ox, y - oy])
        const markerEnd = cs.markerEnd !== 'none' ? cs.markerEnd : el.getAttribute('marker-end') ?? 'none'
        const markerStart = cs.markerStart !== 'none' ? cs.markerStart : el.getAttribute('marker-start') ?? 'none'
        const head = (m: string) => (/cross/i.test(m) ? 'bar' : /circle/i.test(m) ? 'circle' : /point|arrow|triang/i.test(m) ? 'triangle' : 'arrow')
        const xs = line.map((p) => p[0]), ys = line.map((p) => p[1])
        const bounds = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)] as const
        if (closed && fill) {
          if (points.length > 2) { const f = points[0]; if (f[0] !== points[points.length - 1][0] || f[1] !== points[points.length - 1][1]) points.push([...f]) }
          addShape({ type: 'line', x: ox, y: oy, points, ...look }, ...bounds, bounds[2] - bounds[0] > 4 && bounds[3] - bounds[1] > 4)
        } else if (markerEnd !== 'none' || markerStart !== 'none') {
          addShape({ type: 'arrow', x: ox, y: oy, points, ...look, backgroundColor: 'transparent', endArrowhead: markerEnd !== 'none' ? head(markerEnd) : null, startArrowhead: markerStart !== 'none' ? head(markerStart) : null }, ...bounds, false)
        } else {
          if (!stroke) continue
          addShape({ type: 'line', x: ox, y: oy, points, ...look, backgroundColor: 'transparent' }, ...bounds, false)
        }
      }
    }

    // Put each label together with the smallest shape around it, so they move as one.
    const whole = box.width * box.height
    let groups = 0
    for (const t of out) {
      if (t.type !== 'text') continue
      const cx = t.cx as number, cy = t.cy as number
      delete t.cx; delete t.cy
      const home = shapes.filter((sh) => cx >= sh.l && cx <= sh.r && cy >= sh.t && cy <= sh.b && sh.area < whole * 0.5).sort((a, b) => a.area - b.area)[0]
      if (!home) continue
      home.group ??= `g${++groups}`
      t.groupIds = [home.group]
      const target = out.find((e) => e.id === home.id)
      if (target) target.groupIds = [home.group]
    }
    return out
  } finally {
    host.remove()
  }
}

interface Api {
  updateScene: (s: Record<string, unknown>) => void
  getSceneElements: () => readonly Record<string, unknown>[]
}

const handled = new Set<string>()

/**
 * Look through the drawing for a Mermaid diagram that arrived as a picture and rebuild it from editable parts.
 * `files` are the drawing's image files. Quick when there is nothing to do.
 */
export function makeMermaidEditable(api: Api, elements: readonly Record<string, unknown>[], files: Record<string, { mimeType?: string; dataURL?: string }>, onDone?: (parts: number) => void) {
  for (const el of elements) {
    if (el.type !== 'image' || el.isDeleted || typeof el.fileId !== 'string' || handled.has(el.id as string)) continue
    const file = files[el.fileId]
    if (!file || file.mimeType !== 'image/svg+xml' || !file.dataURL) continue
    handled.add(el.id as string)
    const svg = svgFromDataUrl(file.dataURL)
    if (!svg || !isMermaidSvg(svg)) continue
    // wait a frame so the picture is settled on the canvas first
    requestAnimationFrame(() => {
      try {
        const sk = svgToSkeleton(svg, { x: el.x as number, y: el.y as number, width: el.width as number, height: el.height as number })
        if (!sk || sk.length === 0) return
        const made = convertToExcalidrawElements(sk as never, { regenerateIds: true })
        const current = api.getSceneElements()
        const next = current.map((e) => (e.id === el.id ? { ...e, isDeleted: true } : e)).concat(made as never)
        api.updateScene({ elements: next, appState: { selectedElementIds: Object.fromEntries(made.map((m) => [m.id, true])) }, captureUpdate: CaptureUpdateAction.IMMEDIATELY })
        onDone?.(made.length)
      } catch { /* the picture stays as it was */ }
    })
  }
}
