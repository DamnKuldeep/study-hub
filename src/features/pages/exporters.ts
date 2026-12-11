// Getting a page out of the app: Markdown, a web page, or a PDF.
import { saveBlob } from '../../core/saveFile'
import { drawDiagram } from './mermaid'
import { parseBlocks } from './blocks'
import { renderBlock, stripInternalLinks } from './render'

/** Markdown that reads well anywhere: links to other library files become plain words, ==marks== become <mark>. */
export function toMarkdown(title: string, body: string): string {
  const clean = stripInternalLinks(body).replace(/==([^=\n](?:[^=\n]*[^=\n])?)==/g, '<mark>$1</mark>')
  const hasTitle = /^#\s/.test(clean.trimStart())
  return (hasTitle ? '' : `# ${title}\n\n`) + clean.trim() + '\n'
}

const CSS = `
:root { color-scheme: light; }
body { margin: 0; background: #faf6ec; color: #2b2620; font: 17px/1.65 Georgia, 'Iowan Old Style', 'Times New Roman', serif; }
main { max-width: 760px; margin: 0 auto; padding: 56px 28px 96px; }
h1.page-title { font-size: 2.3em; line-height: 1.15; margin: 0 0 0.6em; }
h1, h2, h3, h4 { line-height: 1.25; margin: 1.6em 0 0.4em; font-family: system-ui, 'Segoe UI', sans-serif; }
p, ul, ol, blockquote, pre, table { margin: 0 0 1em; }
a { color: #9a4f1d; } a[data-gone] { color: inherit; text-decoration: none; }
li:has(> input[type=checkbox]) { list-style: none; margin-left: -1.2em; } input[type=checkbox] { margin-right: 8px; }
code, pre { font-family: ui-monospace, Consolas, monospace; font-size: 0.88em; }
code { background: rgba(0,0,0,.07); padding: 1px 5px; border-radius: 5px; }
pre { background: rgba(0,0,0,.06); padding: 14px 16px; border-radius: 10px; overflow: auto; }
pre code { background: none; padding: 0; }
blockquote { border-left: 3px solid #9a4f1d; padding: 2px 16px; color: #5c5246; }
blockquote.callout { border: 0; border-radius: 10px; background: rgba(154,79,29,.1); padding: 10px 16px; color: inherit; }
.callout-label { font: 700 0.72em system-ui, sans-serif; text-transform: uppercase; letter-spacing: .06em; color: #9a4f1d; margin-right: 6px; }
table { border-collapse: collapse; } th, td { border: 1px solid #d9cfb8; padding: 6px 12px; } th { background: rgba(0,0,0,.05); text-align: left; }
hr { border: 0; border-top: 1px solid #d9cfb8; margin: 2em 0; }
mark { background: #ffe58a; padding: 0 2px; border-radius: 3px; }
details { margin: 0 0 1em; } summary { cursor: pointer; font-weight: 600; }
.diagram { margin: 0 0 1em; text-align: center; } .diagram svg { max-width: 100%; height: auto; }
.math-block { overflow-x: auto; margin: 0 0 1em; text-align: center; }
.katex-html { display: none; }
img { max-width: 100%; }
@media print { body { background: #fff; } main { padding: 0; } }
`

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

/** A single self-contained web page. Diagrams are drawn into it; formulas use MathML, which browsers show natively. */
export async function toHtml(title: string, body: string): Promise<string> {
  const parts = await Promise.all(parseBlocks(body).map(async (b) => {
    const m = /^(`{3,}|~{3,})\s*mermaid[^\n]*\n([\s\S]*?)\n?\1\s*$/i.exec(b.text.trim())
    if (m) {
      try { return `<div class="diagram">${await drawDiagram(m[2], false)}</div>` } catch { /* shown as code below */ }
    }
    return renderBlock(b.text, true)
  }))
  const hasTitle = /^#\s/.test(body.trimStart())
  return `<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>${esc(title)}</title><style>${CSS}</style></head><body><main>${hasTitle ? '' : `<h1 class="page-title">${esc(title)}</h1>`}\n${parts.join('\n')}\n</main></body></html>\n`
}

export type PageFormat = 'md' | 'html' | 'pdf'

/** Ask where to save and write the file. Returns the path, or null if cancelled. */
export async function exportPage(format: PageFormat, title: string, body: string): Promise<string | null> {
  if (format === 'md') return saveBlob(new Blob([toMarkdown(title, body)], { type: 'text/markdown' }), title, { name: 'Markdown', ext: 'md' })
  if (format === 'html') return saveBlob(new Blob([await toHtml(title, body)], { type: 'text/html' }), title, { name: 'Web page', ext: 'html' })
  const { pageToPdf } = await import('./pdfExport')
  return saveBlob(await pageToPdf(title, stripInternalLinks(body)), title, { name: 'PDF document', ext: 'pdf' })
}
