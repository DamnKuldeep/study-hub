// Draws a page as a real PDF (selectable text, not a picture). Headings, lists, quotes, code, tables and
// to-do boxes are laid out here. The built-in PDF fonts cover Western European text, so symbols and Greek
// letters outside that are written out in letters, and formulas are shown as their LaTeX source.
import { marked, type Token, type Tokens } from 'marked'
import type { jsPDF } from 'jspdf'
import { pdfSafe } from '../../core/pdfSafe'

const PAGE_W = 595.28
const PAGE_H = 841.89
const M = 56
const BODY = 11
const LH = 1.5

const decode = (s: string) => s.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, '&')

interface Run { text: string; bold?: boolean; italic?: boolean; code?: boolean; mark?: boolean; link?: string }

/** Inline tokens to styled runs. */
function runsOf(tokens: Token[] | undefined, base: Omit<Run, 'text'> = {}): Run[] {
  const out: Run[] = []
  for (const t of tokens ?? []) {
    switch (t.type) {
      case 'strong': out.push(...runsOf((t as Tokens.Strong).tokens, { ...base, bold: true })); break
      case 'em': out.push(...runsOf((t as Tokens.Em).tokens, { ...base, italic: true })); break
      case 'del': out.push(...runsOf((t as Tokens.Del).tokens, base)); break
      case 'link': out.push(...runsOf((t as Tokens.Link).tokens, { ...base, link: (t as Tokens.Link).href })); break
      case 'codespan': out.push({ ...base, text: decode((t as Tokens.Codespan).text), code: true }); break
      case 'br': out.push({ text: '\n' }); break
      case 'image': out.push({ ...base, text: decode((t as Tokens.Image).text || 'image') }); break
      case 'html': {
        const h = (t as Tokens.HTML).text
        if (/^<br\s*\/?>$/i.test(h)) out.push({ text: '\n' })
        break
      }
      default: {
        const tt = t as Tokens.Text
        if (tt.tokens) out.push(...runsOf(tt.tokens, base))
        else out.push(...special({ ...base, text: decode(tt.text ?? '') }))
      }
    }
  }
  return out
}

/** ==marked== text and $formulas$ get their own look. */
function special(run: Run): Run[] {
  if (run.code) return [run]
  const out: Run[] = []
  const re = /==([^=\n]+)==|\$([^$\n]+)\$/g
  let last = 0
  for (let m = re.exec(run.text); m; m = re.exec(run.text)) {
    if (m.index > last) out.push({ ...run, text: run.text.slice(last, m.index) })
    out.push(m[1] !== undefined ? { ...run, text: m[1], mark: true } : { ...run, text: m[2], code: true, italic: true })
    last = m.index + m[0].length
  }
  if (last < run.text.length) out.push({ ...run, text: run.text.slice(last) })
  return out.length ? out : [run]
}

interface Piece { text: string; run: Run; w: number }

class Writer {
  doc: jsPDF
  y = M
  constructor(doc: jsPDF) { this.doc = doc }

  room(h: number) {
    if (this.y + h > PAGE_H - M) { this.doc.addPage(); this.y = M }
  }
  font(run: Run, size: number) {
    const d = this.doc
    if (run.code) { d.setFont('courier', 'normal'); d.setFontSize(size * 0.92) }
    else { d.setFont('helvetica', run.bold && run.italic ? 'bolditalic' : run.bold ? 'bold' : run.italic ? 'italic' : 'normal'); d.setFontSize(size) }
  }
  width(text: string, run: Run, size: number) {
    this.font(run, size)
    return this.doc.getTextWidth(text)
  }
  /** Break runs into lines no wider than `width`. */
  wrap(runs: Run[], width: number, size: number): Piece[][] {
    const lines: Piece[][] = [[]]
    let used = 0
    for (const run of runs) {
      const safe = pdfSafe(run.text)
      const parts = safe.split(/(\n|[ \t]+)/).filter((p) => p !== '')
      for (const p of parts) {
        if (p === '\n') { lines.push([]); used = 0; continue }
        const space = /^[ \t]+$/.test(p)
        const text = space ? ' ' : p
        let w = this.width(text, run, size)
        const line = lines[lines.length - 1]
        if (space && line.length === 0) continue
        if (!space && used + w > width && line.length > 0) {
          lines.push([]); used = 0
        }
        // a single very long word is cut to fit
        if (!space && w > width) {
          let rest = text
          while (rest) {
            let n = rest.length
            while (n > 1 && this.width(rest.slice(0, n), run, size) > width) n--
            const chunk = rest.slice(0, n)
            const cur = lines[lines.length - 1]
            if (cur.length) { lines.push([]); used = 0 }
            lines[lines.length - 1].push({ text: chunk, run, w: this.width(chunk, run, size) })
            rest = rest.slice(n)
            if (rest) { lines.push([]); used = 0 }
            else used = this.width(chunk, run, size)
          }
          continue
        }
        lines[lines.length - 1].push({ text, run, w })
        used += w
      }
    }
    return lines.map((l) => { while (l.length && l[l.length - 1].text === ' ') l.pop(); return l })
  }
  drawLine(line: Piece[], x: number, baseline: number, size: number, color: [number, number, number]) {
    const d = this.doc
    let cx = x
    for (const p of line) {
      this.font(p.run, size)
      if (p.run.mark) { d.setFillColor(255, 229, 138); d.rect(cx - 1, baseline - size * 0.85, p.w + 2, size * 1.1, 'F') }
      if (p.run.code && !p.run.mark) { d.setFillColor(238, 232, 220); d.rect(cx - 1, baseline - size * 0.82, p.w + 2, size * 1.05, 'F') }
      if (p.run.link) d.setTextColor(154, 79, 29)
      else d.setTextColor(...color)
      d.text(p.text, cx, baseline)
      if (p.run.link) {
        d.setDrawColor(154, 79, 29); d.setLineWidth(0.4); d.line(cx, baseline + 1.5, cx + p.w, baseline + 1.5)
        if (/^https?:/i.test(p.run.link)) d.link(cx, baseline - size, p.w, size * 1.2, { url: p.run.link })
      }
      cx += p.w
    }
    d.setTextColor(...color)
  }
  /** A paragraph of runs inside [x, x + width]. */
  para(runs: Run[], x: number, width: number, size = BODY, color: [number, number, number] = [43, 38, 32]) {
    const lines = this.wrap(runs, width, size)
    const step = size * LH
    for (const line of lines) {
      this.room(step)
      this.drawLine(line, x, this.y + size, size, color)
      this.y += step
    }
  }
  gap(h: number) { this.y += h }
}

type Ctx = { x: number; width: number }

function blocks(w: Writer, tokens: Token[], ctx: Ctx) {
  for (const t of tokens) {
    switch (t.type) {
      case 'space': break
      case 'heading': {
        const h = t as Tokens.Heading
        const size = [22, 17, 14, 12.5, 11.5, 11][h.depth - 1]
        w.gap(h.depth <= 2 ? 10 : 6)
        w.room(size * LH * 2)
        w.para(runsOf(h.tokens, { bold: true }), ctx.x, ctx.width, size)
        w.gap(4)
        break
      }
      case 'paragraph':
      case 'text': {
        const p = t as Tokens.Paragraph
        if (p.raw.trim().startsWith('$$')) { formula(w, p.raw, ctx); break }
        w.para(p.tokens ? runsOf(p.tokens) : special({ text: decode(p.text) }), ctx.x, ctx.width)
        if (t.type === 'paragraph') w.gap(7)
        break
      }
      case 'list': listOf(w, t as Tokens.List, ctx); w.gap(4); break
      case 'code': {
        const c = t as Tokens.Code
        if (c.lang?.trim().toLowerCase() === 'mermaid') { codeBox(w, `Diagram (Mermaid)\n${c.text}`, ctx); break }
        codeBox(w, c.text, ctx)
        break
      }
      case 'blockquote': quote(w, t as Tokens.Blockquote, ctx); w.gap(4); break
      case 'hr': {
        w.room(14); w.gap(5)
        w.doc.setDrawColor(200, 190, 170); w.doc.setLineWidth(0.8)
        w.doc.line(ctx.x, w.y, ctx.x + ctx.width, w.y)
        w.gap(9)
        break
      }
      case 'table': table(w, t as Tokens.Table, ctx); w.gap(8); break
      case 'html': {
        const text = decode((t as Tokens.HTML).text.replace(/<summary[^>]*>([\s\S]*?)<\/summary>/gi, '\n$1\n').replace(/<\/?[a-z][^>]*>/gi, '')).trim()
        if (text) { w.para(special({ text }), ctx.x, ctx.width); w.gap(7) }
        break
      }
      default: break
    }
  }
}

function formula(w: Writer, raw: string, ctx: Ctx) {
  const tex = raw.trim().replace(/^\$\$/, '').replace(/\$\$$/, '').trim()
  codeBox(w, tex, ctx, true)
}

function codeBox(w: Writer, text: string, ctx: Ctx, italic = false) {
  const d = w.doc
  const size = 9.5
  const step = size * 1.4
  d.setFont('courier', italic ? 'italic' : 'normal'); d.setFontSize(size)
  const maxChars = Math.max(10, Math.floor((ctx.width - 20) / d.getTextWidth('M')))
  const lines: string[] = []
  for (const raw of pdfSafe(text).replace(/\t/g, '  ').split('\n')) {
    if (raw.length <= maxChars) lines.push(raw)
    else for (let i = 0; i < raw.length; i += maxChars) lines.push(raw.slice(i, i + maxChars))
  }
  w.gap(2)
  w.room(step + 12)
  d.setFillColor(240, 234, 222); d.rect(ctx.x, w.y, ctx.width, 6, 'F'); w.gap(6)
  for (const l of lines) {
    w.room(step)
    d.setFillColor(240, 234, 222); d.rect(ctx.x, w.y, ctx.width, step, 'F')
    d.setFont('courier', italic ? 'italic' : 'normal'); d.setFontSize(size); d.setTextColor(43, 38, 32)
    d.text(l, ctx.x + 10, w.y + size + 1)
    w.y += step
  }
  w.room(6)
  d.setFillColor(240, 234, 222); d.rect(ctx.x, w.y, ctx.width, 6, 'F'); w.gap(12)
}

function listOf(w: Writer, list: Tokens.List, ctx: Ctx) {
  const d = w.doc
  const indent = 20
  list.items.forEach((item, i) => {
    w.room(BODY * LH)
    const base = w.y + BODY
    if (item.task) {
      d.setDrawColor(90, 80, 66); d.setLineWidth(0.8); d.rect(ctx.x + 2, base - 8, 8, 8)
      if (item.checked) { d.setLineWidth(1.3); d.line(ctx.x + 3.5, base - 4, ctx.x + 5.8, base - 1.8); d.line(ctx.x + 5.8, base - 1.8, ctx.x + 9, base - 7.2) }
    } else if (list.ordered) {
      d.setFont('helvetica', 'normal'); d.setFontSize(BODY); d.setTextColor(43, 38, 32)
      d.text(`${(Number(list.start) || 1) + i}.`, ctx.x + 2, base)
    } else {
      d.setFillColor(90, 80, 66); d.circle(ctx.x + 5, base - 3.6, 1.7, 'F')
    }
    const inner = item.tokens.map((t) => (t.type === 'text' ? { ...t, type: 'text' } : t)) as Token[]
    blocks(w, inner, { x: ctx.x + indent, width: ctx.width - indent })
    w.gap(1)
  })
}

const CALLOUT_COLORS: Record<string, [number, number, number]> = { note: [154, 79, 29], tip: [46, 125, 92], warning: [196, 62, 40], important: [120, 70, 160] }
const CALLOUT_LABEL: Record<string, string> = { note: 'Note', tip: 'Tip', warning: 'Warning', important: 'Remember' }

function quote(w: Writer, q: Tokens.Blockquote, ctx: Ctx) {
  const d = w.doc
  const first = q.tokens[0] as Tokens.Paragraph | undefined
  const m = first?.type === 'paragraph' ? /^\[!(\w+)\]\s*/.exec(first.text) : null
  let color: [number, number, number] = [154, 79, 29]
  let inner = q.tokens
  if (m && first) {
    const key = CALLOUT_LABEL[m[1].toLowerCase()] ? m[1].toLowerCase() : 'note'
    color = CALLOUT_COLORS[key]
    const rest = runsOf(first.tokens)
    if (rest[0]) rest[0] = { ...rest[0], text: rest[0].text.replace(/^\[!\w+\]\s*/, '') }
    // the label leads the first paragraph
    inner = [{ type: 'paragraph', raw: '', text: '', tokens: [{ type: 'strong', raw: '', text: '', tokens: [{ type: 'text', raw: '', text: `${CALLOUT_LABEL[key]}  ` }] } as Token, ...rebuild(rest)] } as Token, ...q.tokens.slice(1)]
  }
  const startPage = d.getNumberOfPages()
  const startY = w.y
  w.gap(2)
  blocks(w, inner, { x: ctx.x + 14, width: ctx.width - 14 })
  const endPage = d.getNumberOfPages()
  const endY = w.y
  d.setFillColor(...color)
  for (let p = startPage; p <= endPage; p++) {
    d.setPage(p)
    const top = p === startPage ? startY : M
    const bottom = p === endPage ? endY : PAGE_H - M
    d.rect(ctx.x + 2, top, 2.5, Math.max(0, bottom - top - 2), 'F')
  }
  d.setPage(endPage)
}

/** Runs back into inline tokens, so a rewritten first line can go through the normal path. */
function rebuild(runs: Run[]): Token[] {
  return runs.map((r) => {
    let t: Token = { type: 'text', raw: r.text, text: r.text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;') } as Token
    if (r.code) t = { type: 'codespan', raw: r.text, text: r.text } as Token
    if (r.bold) t = { type: 'strong', raw: r.text, text: r.text, tokens: [t] } as Token
    if (r.italic) t = { type: 'em', raw: r.text, text: r.text, tokens: [t] } as Token
    return t
  })
}

function table(w: Writer, t: Tokens.Table, ctx: Ctx) {
  const d = w.doc
  const cols = t.header.length
  const colW = ctx.width / cols
  const pad = 5
  const size = 10
  const step = size * 1.4
  const rows: { cells: Piece[][][]; head: boolean }[] = [
    { cells: t.header.map((c) => w.wrap(runsOf(c.tokens, { bold: true }), colW - pad * 2, size)), head: true },
    ...t.rows.map((r) => ({ cells: r.map((c) => w.wrap(runsOf(c.tokens), colW - pad * 2, size)), head: false })),
  ]
  w.gap(2)
  for (const row of rows) {
    const lines = Math.max(1, ...row.cells.map((c) => c.length))
    const h = lines * step + pad * 1.6
    w.room(h)
    row.cells.forEach((cell, i) => {
      const x = ctx.x + i * colW
      if (row.head) { d.setFillColor(238, 232, 220); d.rect(x, w.y, colW, h, 'F') }
      d.setDrawColor(200, 190, 170); d.setLineWidth(0.6); d.rect(x, w.y, colW, h)
      cell.forEach((line, li) => w.drawLine(line, x + pad, w.y + pad * 0.8 + size + li * step, size, [43, 38, 32]))
    })
    w.y += h
  }
}

/** The page as a PDF file. */
export async function pageToPdf(title: string, body: string): Promise<Blob> {
  const { jsPDF } = await import('jspdf')
  const doc = new jsPDF({ unit: 'pt', format: 'a4', compress: true })
  doc.setProperties({ title: pdfSafe(title), creator: 'Study Hub' })
  const w = new Writer(doc)
  const ctx = { x: M, width: PAGE_W - M * 2 }
  const hasTitle = /^#\s/.test(body.trimStart())
  if (!hasTitle) {
    w.para([{ text: title, bold: true }], ctx.x, ctx.width, 26)
    doc.setDrawColor(154, 79, 29); doc.setLineWidth(1.5); doc.line(ctx.x, w.y + 2, ctx.x + 56, w.y + 2)
    w.gap(16)
  }
  blocks(w, marked.lexer(body, { gfm: true, breaks: false }), ctx)
  const n = doc.getNumberOfPages()
  for (let p = 1; p <= n; p++) {
    doc.setPage(p)
    doc.setFont('helvetica', 'normal'); doc.setFontSize(8.5); doc.setTextColor(140, 130, 115)
    doc.text(`${pdfSafe(title).slice(0, 60)}  ·  ${p} / ${n}`, PAGE_W / 2, PAGE_H - 30, { align: 'center' })
  }
  return doc.output('blob')
}
