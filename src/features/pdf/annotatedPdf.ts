// A copy of a PDF with your highlights, pen strokes and typed text drawn into it, so they show in any PDF viewer,
// on paper and on a phone. Comments on highlights become sticky notes.
import { BlendMode, LineCapStyle, LineJoinStyle, PDFDocument, PDFHexString, PDFName, StandardFonts, degrees, lineTo, moveTo, popGraphicsState, pushGraphicsState, rgb, setLineCap, setLineJoin, setLineWidth, setStrokingColor, stroke, type PDFFont, type PDFPage } from 'pdf-lib'
import { pdfSafe } from '../../core/pdfSafe'
import type { Annotation, HighlightData, InkData, TextData } from '../../core/types'
import { parse } from './geometry'

const hex = (c: string) => {
  const n = parseInt(c.slice(1), 16)
  return rgb(((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255)
}

/** Where a spot on the page as you see it (fractions from the top-left) lands in the PDF's own coordinates. */
export function mapper(page: PDFPage) {
  const box = page.getCropBox()
  const rot = ((page.getRotation().angle % 360) + 360) % 360
  const W = box.width
  const H = box.height
  const dw = rot % 180 ? H : W
  const dh = rot % 180 ? W : H
  /** From points measured on the displayed page (u right, v down). */
  const abs = (u: number, v: number): [number, number] => {
    switch (rot) {
      case 90: return [box.x + v, box.y + u]
      case 180: return [box.x + W - u, box.y + v]
      case 270: return [box.x + W - v, box.y + H - u]
      default: return [box.x + u, box.y + H - v]
    }
  }
  const frac = (fx: number, fy: number) => abs(fx * dw, fy * dh)
  return { rot, dw, dh, abs, frac }
}

/** Smooth points along the pen stroke (the same curve the viewer draws). */
function smooth(points: [number, number][]): [number, number][] {
  if (points.length < 3) return points
  const out: [number, number][] = [points[0]]
  let prev = points[0]
  for (let i = 1; i < points.length - 1; i++) {
    const c = points[i]
    const e: [number, number] = [(c[0] + points[i + 1][0]) / 2, (c[1] + points[i + 1][1]) / 2]
    const from = i === 1 ? prev : [(points[i - 1][0] + c[0]) / 2, (points[i - 1][1] + c[1]) / 2] as [number, number]
    for (let t = 1; t <= 6; t++) {
      const k = t / 6
      out.push([(1 - k) * (1 - k) * from[0] + 2 * (1 - k) * k * c[0] + k * k * e[0], (1 - k) * (1 - k) * from[1] + 2 * (1 - k) * k * c[1] + k * k * e[1]])
    }
    prev = e
  }
  out.push(points[points.length - 1])
  return out
}

function drawHighlight(page: PDFPage, m: Annotation) {
  const g = mapper(page)
  const d = parse<HighlightData>(m)
  for (const [fx, fy, fw, fh] of d.rects) {
    const a = g.frac(fx, fy)
    const b = g.frac(fx + fw, fy + fh)
    page.drawRectangle({
      x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), width: Math.abs(a[0] - b[0]), height: Math.abs(a[1] - b[1]),
      color: hex(m.color), opacity: 0.55, blendMode: BlendMode.Multiply,
    })
  }
  const first = d.rects[0]
  return first ? g.frac(first[0] + first[2], first[1]) : null
}

function drawInk(page: PDFPage, m: Annotation) {
  const g = mapper(page)
  const d = parse<InkData>(m)
  if (!d.points.length) return
  const pts = smooth(d.points).map(([x, y]) => g.frac(x, y))
  const c = hex(m.color)
  const ops = [
    pushGraphicsState(), setStrokingColor(c), setLineWidth(Math.max(0.5, d.width * g.dw)), setLineCap(LineCapStyle.Round), setLineJoin(LineJoinStyle.Round),
    moveTo(pts[0][0], pts[0][1]),
    ...(pts.length === 1 ? [lineTo(pts[0][0], pts[0][1])] : pts.slice(1).map((p) => lineTo(p[0], p[1]))),
    stroke(), popGraphicsState(),
  ]
  page.pushOperators(...ops)
}

function drawText(page: PDFPage, font: PDFFont, m: Annotation) {
  const g = mapper(page)
  const d = parse<TextData>(m)
  const size = Math.max(4, d.size * g.dw)
  pdfSafe(d.text).split('\n').forEach((line, i) => {
    const [x, y] = g.abs(d.x * g.dw, d.y * g.dh + (1.05 + 1.3 * i) * size)
    page.drawText(line, { x, y, size, font, color: hex(m.color), rotate: degrees(g.rot) })
  })
}

function addNote(doc: PDFDocument, page: PDFPage, at: [number, number], text: string, color: string) {
  const ctx = doc.context
  const c = hex(color)
  const ref = ctx.register(ctx.obj({
    Type: 'Annot', Subtype: 'Text', Rect: [at[0], at[1] - 16, at[0] + 16, at[1]], Contents: PDFHexString.fromText(text), T: PDFHexString.fromText('Study Hub'),
    Name: PDFName.of('Comment'), C: [c.red, c.green, c.blue], F: 4, Open: false,
  }))
  page.node.addAnnot(ref)
}

/** The PDF with everything you have marked on it drawn in. */
export async function annotatePdf(bytes: ArrayBuffer, marks: Annotation[]): Promise<Blob> {
  let doc: PDFDocument
  try {
    doc = await PDFDocument.load(bytes, { updateMetadata: false })
  } catch (e) {
    const msg = String((e as Error).message ?? e)
    throw new Error(/encrypt/i.test(msg)
      ? 'This PDF is password-protected, so a marked-up copy can’t be made. Download the original instead.'
      : 'This PDF could not be read to make a marked-up copy. Download the original instead.')
  }
  const pages = doc.getPages()
  const font = await doc.embedFont(StandardFonts.Helvetica)
  // pen strokes and text go on top of highlights, so the order is highlights first
  const order = (m: Annotation) => (m.kind === 'highlight' ? 0 : m.kind === 'ink' ? 1 : 2)
  for (const m of [...marks].sort((a, b) => order(a) - order(b) || a.created_at - b.created_at)) {
    const page = pages[m.page - 1]
    if (!page) continue
    if (m.kind === 'highlight') {
      const at = drawHighlight(page, m)
      if (at && m.comment?.trim()) addNote(doc, page, at, m.comment.trim(), m.color)
    } else if (m.kind === 'ink') drawInk(page, m)
    else if (m.kind === 'text') drawText(page, font, m)
  }
  const out = await doc.save()
  return new Blob([out.buffer.slice(out.byteOffset, out.byteOffset + out.byteLength) as ArrayBuffer], { type: 'application/pdf' })
}
