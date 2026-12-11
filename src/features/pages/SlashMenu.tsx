import { useEffect, useRef } from 'react'
import type { SlashCommand } from './commands'

/** The list that opens when you type "/" at the start of a block. */
export function SlashMenu({ items, index, onPick, onHover }: { items: SlashCommand[]; index: number; onPick: (c: SlashCommand) => void; onHover: (i: number) => void }) {
  const list = useRef<HTMLDivElement>(null)
  useEffect(() => { list.current?.querySelector<HTMLElement>('.on')?.scrollIntoView({ block: 'nearest' }) }, [index])
  return (
    <div className="card page-pop slash-pop" role="listbox" aria-label="Insert a block" ref={list} onMouseDown={(e) => e.preventDefault()}>
      {items.length === 0 && <div className="hint" style={{ padding: 10 }}>No match. Keep typing, or press Esc.</div>}
      {items.map((c, i) => (
        <button key={c.id} role="option" aria-selected={i === index} className={i === index ? 'on' : ''} onMouseEnter={() => onHover(i)} onMouseDown={(e) => { e.preventDefault(); onPick(c) }}>
          <span className="slash-ico" aria-hidden="true">{ICON[c.id] ?? 'T'}</span>
          <span className="slash-text"><span className="pop-title">{c.label}</span><span className="hint">{c.hint}</span></span>
          {c.syntax && <kbd className="slash-syntax" title="Or type this">{c.syntax}</kbd>}
        </button>
      ))}
    </div>
  )
}

const ICON: Record<string, string> = {
  text: 'Aa', h1: 'H1', h2: 'H2', h3: 'H3', bullet: '•', number: '1.', todo: '☑', toggle: '▸', quote: '❝', note: 'i', tip: '✦', warning: '!', important: '★',
  code: '</>', math: '∑', diagram: '⌘', table: '▦', divider: '—', link: '↗',
}
