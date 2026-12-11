import { useCallback, useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import type { WebService } from '../../core/types'
import { KeyField } from './KeyField'

const ORDER = ['tinyfish', 'exa', 'duckduckgo', 'wikipedia']

/** Web search: the keys, and what each service has left right now. */
export function WebCard() {
  const [services, setServices] = useState<WebService[]>([])
  const refresh = useCallback(() => { ipc.webStatus().then((s) => setServices([...s].sort((a, b) => ORDER.indexOf(a.id) - ORDER.indexOf(b.id)))).catch(() => {}) }, [])
  useEffect(() => { refresh(); const t = setInterval(refresh, 15000); return () => clearInterval(t) }, [refresh])

  return (
    <section className="card settings-card">
      <h2>Web search</h2>
      <p className="hint" style={{ marginTop: 0 }}>The AI decides when to search the web, or you can set it to always or never in the chat. With no key it uses DuckDuckGo and Wikipedia. Free keys make it steadier. They are tried in the order listed below, and a service that has used up its free allowance is skipped until it renews, then picked up again by itself. If none can be used, answers carry on from your files and the AI's own knowledge, and say so.</p>
      <KeyField name="tinyfish_api_key" label="TinyFish API key (free: 12,000 searches a day)" hint="Create one in your TinyFish account (no card needed). Kept in your system's credential store." onChange={refresh} />
      <KeyField name="exa_api_key" label="Exa API key (free: $10 of credit a month)" hint="Get one at dashboard.exa.ai. Kept in your system's credential store." onChange={refresh} />
      <ul className="web-status" aria-label="Web search services">
        {services.map((s) => (
          <li key={s.id}>
            <div className="web-status-head">
              <strong>{s.name}</strong>
              <span className={`chip ${s.state === 'ready' ? 'done' : ''}`}>{s.state === 'ready' ? 'Ready' : s.state === 'waiting' ? 'Waiting' : 'No key'}</span>
            </div>
            <div className="hint">{s.allowance}</div>
            {s.state !== 'no key' && <div className="hint">Used by this app: {s.used_today} today, {s.used_month} this month{s.note ? ` · ${s.note}` : ''}</div>}
          </li>
        ))}
      </ul>
    </section>
  )
}
