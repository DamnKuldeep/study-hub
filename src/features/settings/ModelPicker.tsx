import { useEffect, useMemo, useState } from 'react'
import { ipc } from '../../core/ipc'
import type { ModelEntry, Models } from '../../core/types'

const SHOWN = 60

function Badges({ m }: { m: ModelEntry }) {
  return (
    <>
      {m.vision && <span className="chip">sees images</span>}
      {m.free && <span className="chip done">free</span>}
      {m.context ? <span className="hint">{Math.round(m.context / 1000)}k</span> : null}
    </>
  )
}

/**
 * Choose a model: a few suggestions on top, then the provider's whole list with a search box.
 * A name that is not in the list can be typed in and used as it is.
 */
export function ModelPicker({ provider, value, onChange, visionOnly, none }: {
  provider: 'openrouter' | 'nim'
  value: string
  onChange: (id: string) => void
  visionOnly?: boolean
  /** Text for "no choice" (an empty value), if that is allowed. */
  none?: string
}) {
  const [models, setModels] = useState<Models | null>(null)
  const [error, setError] = useState('')
  const [loading, setLoading] = useState(false)
  const [open, setOpen] = useState(false)
  const [filter, setFilter] = useState('')

  const load = (refresh = false) => {
    setLoading(true)
    setError('')
    ipc.aiModels(provider, refresh).then(setModels).catch((e) => { setModels(null); setError(String(e?.message ?? e)) }).finally(() => setLoading(false))
  }
  useEffect(() => { setModels(null); setOpen(false); setFilter(''); load() }, [provider]) // eslint-disable-line react-hooks/exhaustive-deps

  const pool = useMemo(() => (models?.list ?? []).filter((m) => !visionOnly || m.vision), [models, visionOnly])
  const suggested = useMemo(() => (models?.suggested ?? []).filter((m) => !visionOnly || m.vision), [models, visionOnly])
  const shown = useMemo(() => {
    const words = filter.toLowerCase().split(/\s+/).filter(Boolean)
    const hits = pool.filter((m) => words.every((w) => `${m.id} ${m.name}`.toLowerCase().includes(w)))
    return hits.slice(0, SHOWN)
  }, [pool, filter])
  const typed = filter.trim()
  const known = pool.some((m) => m.id === typed)
  const current = [...pool, ...suggested].find((m) => m.id === value)

  const pick = (id: string) => { onChange(id); setOpen(false); setFilter('') }

  return (
    <div className="model-picker">
      <div className="row">
        <div className="model-current">
          {value ? <><strong>{current?.name ?? value}</strong> <span className="hint">{current && current.name !== value ? value : ''}</span> {current && <Badges m={current} />}</> : <span className="hint">{none ?? 'None chosen yet'}</span>}
        </div>
        <button className="btn" onClick={() => setOpen((o) => !o)}>{open ? 'Close' : 'Change'}</button>
        {value && none && <button className="btn" onClick={() => pick('')}>Clear</button>}
      </div>

      {suggested.length > 0 && (
        <div className="suggest-row" aria-label="Suggested models">
          <span className="hint">Suggested</span>
          {suggested.map((m) => (
            <button key={m.id} className="chip-select" aria-pressed={m.id === value} title={m.id} onClick={() => pick(m.id)}>{m.name}{m.vision ? ' 👁' : ''}</button>
          ))}
        </div>
      )}

      {open && (
        <div className="model-panel">
          <div className="row">
            <input className="input" autoFocus aria-label="Search models or type a model name" placeholder={`Search ${pool.length || ''} models, or type a name`} value={filter}
              onChange={(e) => setFilter(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && typed) pick(known || typed.includes('/') ? typed : (shown[0]?.id ?? typed)) }} />
            <button className="btn" disabled={loading} onClick={() => load(true)}>{loading ? 'Loading…' : 'Refresh'}</button>
          </div>
          {error && <p className="hint">{error} You can still type a model name above and press Enter.</p>}
          {typed && !known && <button className="model-item" onClick={() => pick(typed)}><span>Use “{typed}”</span><span className="hint">as typed</span></button>}
          <ul className="model-scroll">
            {shown.map((m) => (
              <li key={m.id}>
                <button className={`model-item${m.id === value ? ' on' : ''}`} onClick={() => pick(m.id)}>
                  <span className="trunc"><strong>{m.name}</strong> <span className="hint">{m.id !== m.name ? m.id : ''}</span></span>
                  <span className="badges"><Badges m={m} /></span>
                </button>
              </li>
            ))}
            {!loading && !error && shown.length === 0 && <li className="hint">Nothing matches.</li>}
          </ul>
          {pool.length > SHOWN && !typed && <p className="hint">Showing {SHOWN} of {pool.length}. Search to narrow the list.</p>}
        </div>
      )}
    </div>
  )
}
