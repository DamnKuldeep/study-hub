// A page is Markdown on disk. In the editor it is a list of blocks: a paragraph, a heading, a list, a code
// fence and so on, separated by blank lines. Every block is plain Markdown, so nothing is lost either way.

export interface Block { id: number; text: string; /** First line in the file it was read from (1-based). */ line: number }

let counter = 1
export const newId = () => counter++
export const makeBlock = (text = '', line = 0): Block => ({ id: newId(), text, line })

const FENCE = /^(`{3,}|~{3,})/

/** Cut a Markdown document into blocks. Fenced code, $$ maths and <details> keep their blank lines inside. */
export function parseBlocks(md: string): Block[] {
  const lines = md.replace(/\r\n?/g, '\n').split('\n')
  const out: Block[] = []
  let cur: string[] = []
  let start = 0
  let fence: string | null = null
  let math = false
  let details = 0
  const flush = () => {
    if (cur.length) out.push(makeBlock(cur.join('\n'), start + 1))
    cur = []
  }
  lines.forEach((ln, i) => {
    const t = ln.trim()
    if (fence) {
      cur.push(ln)
      if (t.length >= fence.length && [...t].every((c) => c === fence![0])) fence = null
      return
    }
    if (math) {
      cur.push(ln)
      if (t.endsWith('$$')) math = false
      return
    }
    if (details > 0) {
      cur.push(ln)
      details += (t.match(/<details\b/gi)?.length ?? 0) - (t.match(/<\/details>/gi)?.length ?? 0)
      return
    }
    if (t === '') { flush(); return }
    if (!cur.length) start = i
    cur.push(ln)
    const f = FENCE.exec(t)
    if (f) { fence = f[1]; return }
    if (t.startsWith('$$') && !(t.length > 3 && t.endsWith('$$'))) { math = true; return }
    const open = (t.match(/<details\b/gi)?.length ?? 0) - (t.match(/<\/details>/gi)?.length ?? 0)
    if (open > 0) details = open
  })
  flush()
  return out
}

/** Back to a file. Empty blocks are only a place to type, so they are left out. */
export function serialize(blocks: Block[]): string {
  const parts = blocks.map((b) => b.text.replace(/\s+$/, '')).filter((t) => t.trim() !== '')
  return parts.length ? parts.join('\n\n') + '\n' : ''
}

export type Kind = 'empty' | 'heading' | 'todo' | 'bullet' | 'number' | 'quote' | 'callout' | 'code' | 'mermaid' | 'math' | 'table' | 'divider' | 'toggle' | 'paragraph'

export function kindOf(text: string): Kind {
  const t = text.trim()
  if (!t) return 'empty'
  if (/^(`{3,}|~{3,})\s*mermaid\b/i.test(t)) return 'mermaid'
  if (FENCE.test(t)) return 'code'
  if (t.startsWith('$$')) return 'math'
  if (/^<details\b/i.test(t)) return 'toggle'
  if (/^(-{3,}|\*{3,}|_{3,})$/.test(t)) return 'divider'
  if (/^#{1,6}\s/.test(t)) return 'heading'
  if (/^>\s*\[!\w+\]/.test(t)) return 'callout'
  if (t.startsWith('>')) return 'quote'
  if (/^\s*[-*+]\s+\[[ xX]\]\s/.test(text)) return 'todo'
  if (/^\s*[-*+]\s/.test(text)) return 'bullet'
  if (/^\s*\d+[.)]\s/.test(text)) return 'number'
  if (t.startsWith('|') && t.includes('\n')) return 'table'
  return 'paragraph'
}

/** Is a fence, $$ block or <details> still open at the end of `text`? Then Enter must add a line, not a block. */
export function isOpen(text: string): boolean {
  let fence: string | null = null
  let math = false
  let details = 0
  for (const ln of text.split('\n')) {
    const t = ln.trim()
    if (fence) { if (t.length >= fence.length && [...t].every((c) => c === fence![0])) fence = null; continue }
    if (math) { if (t.endsWith('$$')) math = false; continue }
    const f = FENCE.exec(t)
    if (f) { fence = f[1]; continue }
    if (t.startsWith('$$') && !(t.length > 3 && t.endsWith('$$'))) { math = true; continue }
    details += (t.match(/<details\b/gi)?.length ?? 0) - (t.match(/<\/details>/gi)?.length ?? 0)
  }
  return !!fence || math || details > 0
}

export type EnterResult =
  | { act: 'native' }
  | { act: 'edit'; text: string; caret: number }
  | { act: 'split'; before: string; after: string }
  | { act: 'leave'; text: string }

const LIST = /^(\s*)([-*+]|\d+[.)])\s+(\[[ xX]\]\s+)?(.*)$/
const QUOTE = /^(\s*>\s?)(.*)$/

/** What pressing Enter should do with the caret at `pos` in `text`. */
export function onEnter(text: string, pos: number): EnterResult {
  if (isOpen(text.slice(0, pos)) || isOpen(text)) return { act: 'native' }
  const lineStart = text.lastIndexOf('\n', pos - 1) + 1
  const nl = text.indexOf('\n', pos)
  const lineEnd = nl === -1 ? text.length : nl
  const line = text.slice(lineStart, lineEnd)
  const before = text.slice(0, pos)
  const after = text.slice(pos)
  const drop = () => text.slice(0, lineStart).replace(/\n$/, '') + (lineEnd < text.length ? '\n' + text.slice(lineEnd + 1) : '')

  const list = LIST.exec(line)
  if (list) {
    const [, indent, marker, todo, content] = list
    if (content.trim() === '') return { act: 'leave', text: drop().trimEnd() }
    const next = /^\d/.test(marker) ? `${parseInt(marker, 10) + 1}${marker.slice(-1)}` : marker
    const ins = `\n${indent}${next} ${todo ? '[ ] ' : ''}`
    return { act: 'edit', text: before + ins + after, caret: pos + ins.length }
  }
  const quote = QUOTE.exec(line)
  if (quote && line.trimStart().startsWith('>')) {
    if (quote[2].trim() === '') return { act: 'leave', text: drop().trimEnd() }
    const ins = `\n${quote[1]}`
    return { act: 'edit', text: before + ins + after, caret: pos + ins.length }
  }
  if (line.trimStart().startsWith('|') && text.includes('\n')) {
    const cols = Math.max(1, (line.match(/\|/g)?.length ?? 2) - 1)
    const row = '\n|' + '  |'.repeat(cols)
    const at = lineEnd
    return { act: 'edit', text: text.slice(0, at) + row + text.slice(at), caret: at + 3 }
  }
  return { act: 'split', before, after }
}

const PREFIX = /^(\s*)(#{1,6}\s+|>\s?|[-*+]\s+\[[ xX]\]\s+|[-*+]\s+|\d+[.)]\s+)?/

export type Turn = 'text' | 'h1' | 'h2' | 'h3' | 'bullet' | 'number' | 'todo' | 'quote'

/** Change what a block is, keeping its words. */
export function turnInto(text: string, to: Turn): string {
  const lines = text.split('\n').map((l) => l.replace(PREFIX, '$1'))
  if (to === 'h1' || to === 'h2' || to === 'h3') {
    const hashes = '#'.repeat(Number(to[1]))
    return `${hashes} ${lines.join(' ').trim()}`
  }
  if (to === 'text') return lines.map((l) => l.trimStart()).join('\n')
  return lines.map((l, i) => {
    const body = l.trimStart()
    if (to === 'bullet') return `- ${body}`
    if (to === 'todo') return `- [ ] ${body}`
    if (to === 'number') return `${i + 1}. ${body}`
    return `> ${body}`
  }).join('\n')
}

/** Wrap the selection (or place markers around the caret). */
export function wrap(text: string, a: number, b: number, open: string, close = open): { text: string; start: number; end: number } {
  const sel = text.slice(a, b)
  // pressing the same shortcut again takes the markers off
  if (sel.startsWith(open) && sel.endsWith(close) && sel.length >= open.length + close.length) {
    const inner = sel.slice(open.length, sel.length - close.length)
    return { text: text.slice(0, a) + inner + text.slice(b), start: a, end: a + inner.length }
  }
  if (text.slice(a - open.length, a) === open && text.slice(b, b + close.length) === close && open !== '') {
    return { text: text.slice(0, a - open.length) + sel + text.slice(b + close.length), start: a - open.length, end: b - open.length }
  }
  return { text: text.slice(0, a) + open + sel + close + text.slice(b), start: a + open.length, end: b + open.length }
}

/** Switch the nth task-list checkbox in a block. */
export function toggleTodo(text: string, index: number): string {
  let n = -1
  return text.replace(/^(\s*[-*+]\s+)\[([ xX])\]/gm, (whole, pre: string, mark: string) => {
    n += 1
    return n === index ? `${pre}[${mark === ' ' ? 'x' : ' '}]` : whole
  })
}

export interface Heading { level: number; text: string; block: number }

export function outline(blocks: Block[]): Heading[] {
  const out: Heading[] = []
  blocks.forEach((b, i) => {
    const m = /^(#{1,3})\s+(.+)$/m.exec(b.text)
    if (m && kindOf(b.text) === 'heading') out.push({ level: m[1].length, text: m[2].replace(/[*_`~=]/g, ''), block: i })
  })
  return out
}

export function countWords(md: string): number {
  return (md.replace(/```[\s\S]*?```/g, ' ').match(/[\p{L}\p{N}'’-]+/gu) ?? []).length
}
