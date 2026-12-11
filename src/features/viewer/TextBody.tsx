import { marked } from 'marked'
import DOMPurify from 'dompurify'
import { useEffect, useMemo, useRef, useState } from 'react'
import { vaultUrl } from '../../core/vault'
import type { Item } from '../../core/types'

const MAX_CHARS = 2_000_000

/** Plain text and code to read, with line numbers. Markdown can be shown formatted. */
export function TextBody({ item, line }: { item: Item; line?: number }) {
  const [text, setText] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const isMarkdown = item.ext === 'md' || item.ext === 'markdown'
  const [formatted, setFormatted] = useState(isMarkdown && !line)
  const box = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!item.blob_hash) return
    let dead = false
    fetch(vaultUrl(item.blob_hash, item.ext ?? 'txt'))
      .then((r) => r.text())
      .then((t) => !dead && setText(t.length > MAX_CHARS ? t.slice(0, MAX_CHARS) : t))
      .catch((e) => !dead && setError(String(e)))
    return () => { dead = true }
  }, [item.blob_hash, item.ext])

  const html = useMemo(
    () => (formatted && text !== null ? DOMPurify.sanitize(marked.parse(text, { async: false }) as string) : ''),
    [formatted, text],
  )
  const lines = useMemo(() => (text ?? '').split('\n'), [text])

  // Jump to the line a search result pointed at.
  useEffect(() => {
    if (!line || formatted || text === null) return
    box.current?.querySelector<HTMLElement>(`[data-line="${line}"]`)?.scrollIntoView({ block: 'center' })
  }, [line, formatted, text])

  if (error) return <p className="empty">{error}</p>
  if (text === null) return <p className="hint">Opening…</p>
  return (
    <div className="text-body">
      {isMarkdown && (
        <div className="text-tools">
          <button className="btn" onClick={() => setFormatted(!formatted)}>{formatted ? 'Show source' : 'Show formatted'}</button>
        </div>
      )}
      {formatted
        ? <article className="markdown" dangerouslySetInnerHTML={{ __html: html }} />
        : (
          <div className="code" ref={box}>
            {lines.map((l, i) => (
              <div key={i} data-line={i + 1} className={`code-line${line && i + 1 >= line && i + 1 < line + 5 ? ' target' : ''}`}>
                <span className="code-no">{i + 1}</span>
                <span className="code-text">{l || ' '}</span>
              </div>
            ))}
          </div>
        )}
    </div>
  )
}
