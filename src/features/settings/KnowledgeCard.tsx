import { useEffect, useState } from 'react'
import { formatClock } from '../../core/format'
import { ipc } from '../../core/ipc'
import { toast } from '../../core/ui/toast'
import type { KnowledgeStatus, Passage } from '../../core/types'
import './settings.css'

function where(anchor: string): string {
  const [kind, n] = anchor.split(':')
  const v = Number(n)
  if (kind === 'p' && v > 0) return `page ${v}`
  if (kind === 't') return formatClock(v)
  if (kind === 'l' && v > 0) return `line ${v}`
  return ''
}

/** What the AI can read, and a box to check what a search for some words would find. */
export function KnowledgeCard() {
  const [k, setK] = useState<KnowledgeStatus | null>(null)
  const [question, setQuestion] = useState('')
  const [found, setFound] = useState<Passage[] | null>(null)
  const [busy, setBusy] = useState(false)

  const load = () => { ipc.aiKnowledge().then(setK).catch(() => {}) }
  useEffect(() => {
    load()
    const timer = setInterval(load, 5000)
    return () => clearInterval(timer)
  }, [])

  if (!k) return null
  const search = async () => {
    setBusy(true)
    try { setFound(await ipc.aiRetrieve(question.trim(), undefined, 6)) } catch (e) { toast.error(e) } finally { setBusy(false) }
  }

  return (
    <section className="card settings-card">
      <h2>What the AI can read</h2>
      <p style={{ margin: 0 }}>{k.items} {k.items === 1 ? 'file' : 'files'} read, cut into {k.chunks} passages. New and changed files are picked up automatically.</p>
      <p className="hint">When you ask something, the AI searches these passages by their words, then reads around what it found, skims whole files, or looks at page pictures when it needs more. Pages that are scans can be read with a vision model: open the PDF and use “Read scanned pages”.</p>

      <h3>Try a search</h3>
      <div className="row">
        <input className="input" aria-label="Words to search for" placeholder="Words from the passage you want to find" value={question} onChange={(e) => setQuestion(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && question.trim() && search()} />
        <button className="btn" disabled={!question.trim() || busy} onClick={search}>Find</button>
      </div>
      {found && (found.length === 0 ? <p className="hint">Nothing found.</p> : (
        <ul className="found">
          {found.map((p) => (
            <li key={p.id}>
              <strong>{p.item_title}</strong> <span className="hint">{where(p.anchor)}</span>
              <p>{p.text.length > 220 ? `${p.text.slice(0, 220)}…` : p.text}</p>
            </li>
          ))}
        </ul>
      ))}
    </section>
  )
}
