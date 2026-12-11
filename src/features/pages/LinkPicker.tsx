import { useEffect, useMemo, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { kindLabel } from '../../core/format'
import type { Item } from '../../core/types'

let cache: Item[] | null = null

/** Choose a file or page in the library to link to. Opens under the block being written. */
export function LinkPicker({ onPick, onClose, exclude }: { onPick: (item: Item) => void; onClose: () => void; exclude?: string }) {
  const [items, setItems] = useState<Item[]>(cache ?? [])
  const [q, setQ] = useState('')
  const [sel, setSel] = useState(0)
  const input = useRef<HTMLInputElement>(null)

  useEffect(() => {
    input.current?.focus()
    ipc.recentItems(1000).then((r) => { cache = r; setItems(r) }).catch(() => {})
  }, [])

  const shown = useMemo(() => {
    const t = q.trim().toLowerCase()
    const all = items.filter((i) => i.id !== exclude)
    return (t ? all.filter((i) => i.title.toLowerCase().includes(t)) : all).slice(0, 8)
  }, [items, q, exclude])

  useEffect(() => setSel(0), [q])

  return (
    <div className="card page-pop link-pop" role="dialog" aria-label="Link to a file" onMouseDown={(e) => e.preventDefault()}>
      <input
        ref={input} className="input" placeholder="Search your library…" value={q} onChange={(e) => setQ(e.target.value)}
        onBlur={(e) => { if (!(e.relatedTarget as HTMLElement | null)?.closest?.('.link-pop')) onClose() }}
        onKeyDown={(e) => {
          if (e.key === 'Escape') { e.preventDefault(); onClose() }
          else if (e.key === 'ArrowDown') { e.preventDefault(); setSel((s) => Math.min(shown.length - 1, s + 1)) }
          else if (e.key === 'ArrowUp') { e.preventDefault(); setSel((s) => Math.max(0, s - 1)) }
          else if (e.key === 'Enter' && shown[sel]) { e.preventDefault(); onPick(shown[sel]) }
        }}
      />
      <div className="page-pop-list">
        {shown.length === 0 && <div className="hint" style={{ padding: 10 }}>{items.length ? 'Nothing matches.' : 'Your library is empty.'}</div>}
        {shown.map((i, n) => (
          <button key={i.id} className={n === sel ? 'on' : ''} onMouseEnter={() => setSel(n)} onMouseDown={(e) => { e.preventDefault(); onPick(i) }}>
            <span className="kind-badge" data-kind={i.ext === 'md' ? 'page' : i.kind}>{kindLabel(i)}</span>
            <span className="pop-title">{i.title}</span>
          </button>
        ))}
      </div>
    </div>
  )
}
