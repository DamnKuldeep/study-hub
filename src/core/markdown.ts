// Turns an answer written in Markdown (with LaTeX maths) into safe HTML.
// Maths is lifted out before the Markdown is read, so underscores, asterisks and bars inside formulas survive,
// and put back (already drawn by KaTeX) after the text has been cleaned.
import DOMPurify from 'dompurify'
import katex from 'katex'
import { marked } from 'marked'
import 'katex/dist/katex.min.css'

type Piece = { tex: string; display: boolean }

const FENCE = /(```[\s\S]*?(?:```|$)|~~~[\s\S]*?(?:~~~|$)|`[^`\n]+`)/g
const DISPLAY = /\$\$([\s\S]+?)\$\$|\\\[([\s\S]+?)\\\]/g
const INLINE = /\\\(([\s\S]+?)\\\)|\$(?![\s$])((?:\\.|[^$\\\n])+?)(?<![\s\\])\$(?!\d)/g

/** Take the formulas out of text that is not code, leaving markers behind. */
export function liftMath(text: string): { text: string; pieces: Piece[] } {
  const pieces: Piece[] = []
  const hold = (tex: string, display: boolean) => {
    pieces.push({ tex: tex.trim(), display })
    return `MATHHOLD${pieces.length - 1}X`
  }
  const text2 = text.split(FENCE).map((part, i) => {
    if (i % 2 === 1) return part // code, left alone
    return part
      .replace(DISPLAY, (_m, a: string | undefined, b: string | undefined) => hold(a ?? b ?? '', true))
      .replace(INLINE, (_m, a: string | undefined, b: string | undefined) => hold(a ?? b ?? '', false))
  }).join('')
  return { text: text2, pieces }
}

function draw(p: Piece): string {
  try {
    return katex.renderToString(p.tex, { displayMode: p.display, throwOnError: false, strict: 'ignore', trust: false, output: 'htmlAndMathml' })
  } catch {
    const esc = p.tex.replace(/&/g, '&amp;').replace(/</g, '&lt;')
    return `<code>${esc}</code>`
  }
}

/** The finished HTML. `cite` may change the sanitised text before the formulas go back in. */
export function renderMarkdown(text: string, cite?: (html: string) => string): string {
  const { text: lifted, pieces } = liftMath(text)
  const raw = marked.parse(lifted, { async: false, breaks: true, gfm: true }) as string
  let html = DOMPurify.sanitize(raw)
  if (cite) html = cite(html)
  const put = (n: string) => {
    const p = pieces[Number(n)]
    return p ? { p, html: draw(p) } : null
  }
  return html
    // a formula alone in its paragraph is shown on its own line
    .replace(/<p>\s*MATHHOLD(\d+)X\s*<\/p>/g, (whole, n: string) => {
      const m = put(n)
      return m ? (m.p.display ? `<div class="math-block">${m.html}</div>` : `<p>${m.html}</p>`) : whole
    })
    .replace(/MATHHOLD(\d+)X/g, (whole, n: string) => {
      const m = put(n)
      return m ? (m.p.display ? `<span class="math-block">${m.html}</span>` : m.html) : whole
    })
}
