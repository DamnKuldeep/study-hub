import { useEffect, useMemo, useRef, useState } from 'react'
import type { Annotation, HighlightData, InkData, TextData } from '../../core/types'
import { hitTest, parse, simplify, smoothPath, TEXT_SIZE, textBox } from './geometry'
import { TextLayer, type PdfDoc } from './pdfjs'

export type Tool = 'none' | 'highlight' | 'draw' | 'erase' | 'text'

interface Props {
  doc: PdfDoc
  pageNumber: number
  scale: number
  /** Size of the first page at scale 1, used until this page has been measured. */
  base: { w: number; h: number }
  marks: Annotation[]
  tool: Tool
  penColor: string
  penWidth: number
  textColor: string
  /** This page is within what you've marked as read. */
  read: boolean
  onClickMark: (mark: Annotation, at: { x: number; y: number }) => void
  onDraw: (page: number, data: InkData) => void
  onErase: (mark: Annotation) => void
  onAddText: (page: number, data: TextData) => void
}

/** One page: the picture, its selectable text, and the highlights, pen strokes and notes on top. */
export function PdfPage({ doc, pageNumber, scale, base, marks, tool, penColor, penWidth, textColor, read, onClickMark, onDraw, onErase, onAddText }: Props) {
  const wrap = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const text = useRef<HTMLDivElement>(null)
  const [near, setNear] = useState(false)
  const [dims, setDims] = useState<{ w: number; h: number; scale: number } | null>(null)
  const [stroke, setStroke] = useState<[number, number][] | null>(null)
  const [hot, setHot] = useState<string | null>(null)
  const [typing, setTyping] = useState<{ x: number; y: number } | null>(null)

  // Only pages near the screen are drawn, which keeps long documents light.
  useEffect(() => {
    const el = wrap.current
    if (!el) return
    const io = new IntersectionObserver(([e]) => setNear(e.isIntersecting), { rootMargin: '1500px 0px' })
    io.observe(el)
    return () => io.disconnect()
  }, [])

  useEffect(() => {
    if (!near) {
      const c = canvas.current
      if (c) { c.width = 0; c.height = 0 }
      text.current?.replaceChildren()
      return
    }
    let cancelled = false
    let render: { cancel(): void; promise: Promise<unknown> } | null = null
    let layer: { cancel(): void } | null = null
    ;(async () => {
      const page = await doc.getPage(pageNumber)
      const viewport = page.getViewport({ scale })
      const c = canvas.current
      const t = text.current
      if (cancelled || !c || !t) return
      const dpr = window.devicePixelRatio || 1
      c.width = Math.floor(viewport.width * dpr)
      c.height = Math.floor(viewport.height * dpr)
      c.style.width = `${viewport.width}px`
      c.style.height = `${viewport.height}px`
      setDims({ w: viewport.width, h: viewport.height, scale })
      render = page.render({ canvas: c, viewport, transform: dpr === 1 ? undefined : [dpr, 0, 0, dpr, 0, 0] })
      await render.promise
      if (cancelled) return
      t.replaceChildren()
      const tl = new TextLayer({ textContentSource: page.streamTextContent(), container: t, viewport })
      layer = tl
      await tl.render()
    })().catch(() => { /* a cancelled render is expected when zooming or scrolling away */ })
    return () => {
      cancelled = true
      render?.cancel()
      layer?.cancel()
    }
  }, [near, doc, pageNumber, scale])

  const measured = dims && dims.scale === scale
  const w = measured ? dims.w : base.w * scale
  const h = measured ? dims.h : base.h * scale
  const parsed = useMemo(() => marks.map((m) => ({ m, d: parse<HighlightData & InkData & TextData>(m) })), [marks])

  const fraction = (clientX: number, clientY: number): [number, number] => {
    const r = wrap.current!.getBoundingClientRect()
    return [(clientX - r.left) / r.width, (clientY - r.top) / r.height]
  }
  const markAt = (clientX: number, clientY: number) => {
    const [x, y] = fraction(clientX, clientY)
    return hitTest(marks, x, y, h / w)
  }

  // A plain click (no text selected) on a mark opens it.
  const onMouseUp = (e: React.MouseEvent) => {
    if (tool !== 'none' || !(window.getSelection()?.isCollapsed ?? true)) return
    const hit = markAt(e.clientX, e.clientY)
    if (hit) onClickMark(hit, { x: e.clientX, y: e.clientY })
  }

  const draw = {
    onPointerDown: (e: React.PointerEvent) => {
      e.currentTarget.setPointerCapture(e.pointerId)
      setStroke([fraction(e.clientX, e.clientY)])
    },
    onPointerMove: (e: React.PointerEvent) => {
      if (!stroke) return
      const p = fraction(e.clientX, e.clientY)
      const last = stroke[stroke.length - 1]
      if (Math.hypot((p[0] - last[0]) * w, (p[1] - last[1]) * h) >= 1.5) setStroke([...stroke, p])
    },
    onPointerUp: () => {
      // A single tap leaves a dot, like a real pen.
      if (stroke) onDraw(pageNumber, { points: stroke.length > 1 ? simplify(stroke) : [stroke[0], stroke[0]], width: penWidth })
      setStroke(null)
    },
    onPointerCancel: () => setStroke(null),
  }

  const erase = {
    onPointerDown: (e: React.PointerEvent) => {
      e.currentTarget.setPointerCapture(e.pointerId)
      const m = markAt(e.clientX, e.clientY)
      if (m) onErase(m)
    },
    onPointerMove: (e: React.PointerEvent) => {
      const m = markAt(e.clientX, e.clientY)
      setHot(m?.id ?? null)
      if (m && e.buttons === 1) onErase(m)
    },
    onPointerLeave: () => setHot(null),
  }

  const commitText = (value: string) => {
    const t = typing
    setTyping(null)
    if (!t || !value.trim()) return
    const box = textBox(value, TEXT_SIZE, h / w)
    onAddText(pageNumber, { x: t.x, y: t.y, ...box, size: TEXT_SIZE, text: value.trimEnd() })
  }

  return (
    <div
      ref={wrap} className={`pdf-page tool-${tool}${read ? ' read' : ''}`} data-page={pageNumber} onMouseUp={onMouseUp}
      style={{ width: w, height: h, ['--scale-factor' as string]: scale, ['--total-scale-factor' as string]: scale, ['--user-unit' as string]: 1 }}
    >
      <canvas ref={canvas} />
      {read && <span className="read-badge" title="You marked this page as read">Read</span>}
      <svg className="pdf-marks" width={w} height={h}>
        {parsed.map(({ m, d }) => {
          const fade = hot === m.id ? 0.3 : 1
          if (m.kind === 'highlight') {
            return (
              <g key={m.id} fill={m.color} fillOpacity={0.5 * fade} className={m.comment ? 'has-comment' : undefined}>
                {d.rects.map(([x, y, rw, rh], i) => <rect key={i} x={x * w} y={y * h} width={rw * w} height={rh * h} rx={2} />)}
              </g>
            )
          }
          if (m.kind === 'text') {
            return (
              <foreignObject key={m.id} x={d.x * w} y={d.y * h} width={d.w * w + 40} height={d.h * h + 10} opacity={fade}>
                <div className="pdf-text" style={{ color: m.color, fontSize: d.size * w }}>{d.text}</div>
              </foreignObject>
            )
          }
          return (
            <path key={m.id} d={smoothPath(d.points, w, h)} stroke={m.color} strokeWidth={Math.max(1, d.width * w)} opacity={fade} fill="none" strokeLinecap="round" strokeLinejoin="round" />
          )
        })}
        {stroke && <path d={smoothPath(stroke, w, h)} stroke={penColor} strokeWidth={Math.max(1, penWidth * w)} fill="none" strokeLinecap="round" strokeLinejoin="round" />}
      </svg>
      <div ref={text} className="textLayer" />
      {tool === 'draw' && <div className="pdf-tool pdf-draw" {...draw} />}
      {tool === 'erase' && <div className="pdf-tool pdf-erase" {...erase} />}
      {/* A click, not a press: a press would let the browser pull focus away from the box that opens. */}
      {tool === 'text' && !typing && (
        <div className="pdf-tool pdf-textplace" onClick={(e) => { const [x, y] = fraction(e.clientX, e.clientY); setTyping({ x, y }) }} />
      )}
      {typing && (
        <textarea
          className="pdf-text-editor" autoFocus rows={1} placeholder="Type here"
          style={{ left: typing.x * w, top: typing.y * h, color: textColor, fontSize: TEXT_SIZE * w, maxWidth: w - typing.x * w - 8 }}
          onBlur={(e) => commitText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Escape') { e.currentTarget.value = ''; e.currentTarget.blur() }
            else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) e.currentTarget.blur()
          }}
        />
      )}
    </div>
  )
}
