import { Fragment, useMemo } from 'react'
import { renderMarkdown } from '../../core/markdown'
import { Visual } from './visuals/Visual'
import { ErrorBoundary } from '../../core/ui/ErrorBoundary'

const BLOCK = /<pre><code class="language-(chart|mermaid|quiz|network|sketch)">([\s\S]*?)<\/code><\/pre>/g

type Part = { html: string } | { kind: 'chart' | 'mermaid' | 'quiz' | 'network' | 'sketch'; code: string }

const decode = (html: string) => new DOMParser().parseFromString(html, 'text/html').documentElement.textContent ?? ''

/** The answer as formatted text. Chart, Mermaid and quiz blocks inside it are drawn as pictures and widgets. */
export function Answer({ text }: { text: string }) {
  const parts = useMemo<Part[]>(() => {
    const html = renderMarkdown(text)
    const out: Part[] = []
    let last = 0
    for (const m of html.matchAll(BLOCK)) {
      out.push({ html: html.slice(last, m.index) })
      out.push({ kind: m[1] as 'chart' | 'mermaid' | 'quiz' | 'network' | 'sketch', code: decode(m[2]).trim() })
      last = (m.index ?? 0) + m[0].length
    }
    out.push({ html: html.slice(last) })
    return out.filter((p) => !('html' in p) || p.html.trim())
  }, [text])
  return (
    <div className="answer">
      {parts.map((p, i) => ('html' in p ? <div key={i} className="answer-text" dangerouslySetInnerHTML={{ __html: p.html }} /> : <Fragment key={i}><ErrorBoundary what="This picture"><Visual kind={p.kind} code={p.code} /></ErrorBoundary></Fragment>))}
    </div>
  )
}
