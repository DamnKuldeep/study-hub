import { useMemo, useState } from 'react'
import { Dialog } from '../../core/ui/Dialog'
import { formatClock, formatLength } from '../../core/format'
import type { VideoChoice } from '../../core/types'

export interface PickerVideo extends VideoChoice {
  /** A small label next to the title, e.g. "New". */
  tag?: string
  /** Ticked when the list opens. */
  checked: boolean
}

interface Props {
  title: string
  /** One or two sentences under the title. */
  intro: string
  videos: PickerVideo[]
  confirmLabel: (count: number) => string
  /** `chosen` are ticked, `leftOut` are not. */
  onConfirm: (chosen: VideoChoice[], leftOut: VideoChoice[]) => void
  onClose: () => void
}

/** Choose which videos of a YouTube playlist to add. Used when importing a playlist and when checking for new videos. */
export function VideoPicker({ title, intro, videos, confirmLabel, onConfirm, onClose }: Props) {
  const [ticked, setTicked] = useState(() => new Set(videos.filter((v) => v.checked).map((v) => v.external_id)))
  const [query, setQuery] = useState('')
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase()
    return q ? videos.filter((v) => v.title.toLowerCase().includes(q)) : videos
  }, [videos, query])

  const toggle = (id: string) => setTicked((t) => { const n = new Set(t); if (n.has(id)) n.delete(id); else n.add(id); return n })
  const setMany = (list: PickerVideo[], on: boolean) => setTicked((t) => { const n = new Set(t); list.forEach((v) => (on ? n.add(v.external_id) : n.delete(v.external_id))); return n })

  const chosen = videos.filter((v) => ticked.has(v.external_id))
  const seconds = chosen.reduce((n, v) => n + v.duration, 0)

  return (
    <Dialog title={title} onClose={onClose} wide>
      <p className="hint" style={{ margin: 0 }}>{intro}</p>
      <div className="picker-tools">
        {videos.length > 8 && <input className="input" type="search" placeholder="Filter by title" aria-label="Filter videos" value={query} onChange={(e) => setQuery(e.target.value)} />}
        <button type="button" className="btn ghost" onClick={() => setMany(shown, true)}>Select {query ? 'shown' : 'all'}</button>
        <button type="button" className="btn ghost" onClick={() => setMany(shown, false)}>Clear {query ? 'shown' : 'all'}</button>
      </div>
      <div className="picker-list" role="group" aria-label="Videos">
        {shown.map((v) => (
          <label key={v.external_id} className={`picker-row${ticked.has(v.external_id) ? ' on' : ''}`}>
            <input type="checkbox" checked={ticked.has(v.external_id)} onChange={() => toggle(v.external_id)} />
            <span className="picker-title">{v.title}</span>
            {v.tag && <span className="chip">{v.tag}</span>}
            <span className="hint">{v.duration ? formatClock(v.duration) : ''}</span>
          </label>
        ))}
        {shown.length === 0 && <p className="hint" style={{ padding: 12 }}>No video matches that.</p>}
      </div>
      <div className="actions picker-actions">
        <span className="hint">{chosen.length} of {videos.length} selected{seconds ? ` · ${formatLength(seconds)}` : ''}</span>
        <span style={{ flex: 1 }} />
        <button type="button" className="btn" onClick={onClose}>Cancel</button>
        <button type="button" className="btn primary" disabled={chosen.length === 0 && !videos.some((v) => v.tag)} onClick={() => onConfirm(chosen, videos.filter((v) => !ticked.has(v.external_id)))}>
          {confirmLabel(chosen.length)}
        </button>
      </div>
    </Dialog>
  )
}
