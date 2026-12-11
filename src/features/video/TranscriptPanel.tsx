import { useEffect, useMemo, useState } from 'react'
import { formatClock } from '../../core/format'
import { ipc } from '../../core/ipc'
import { SOURCE_LABEL, useTranscripts } from '../../core/transcripts'
import type { Transcript } from '../../core/types'

/** What was said, line by line. Click a line to jump there. */
export function TranscriptPanel({ itemId, onJump, canCaption }: { itemId: string; onJump?: (seconds: number) => void; canCaption: boolean }) {
  const [t, setT] = useState<Transcript | null | undefined>(undefined)
  const [q, setQ] = useState('')
  const { jobs, version, make, stop } = useTranscripts()
  const job = jobs[itemId]
  useEffect(() => { ipc.transcriptGet(itemId).then(setT).catch(() => setT(null)) }, [itemId, version])

  const needle = q.trim().toLowerCase()
  const lines = useMemo(() => (t?.segments ?? []).filter((s) => !needle || s.text.toLowerCase().includes(needle)), [t, needle])

  if (t === undefined) return null
  if (!t) {
    return (
      <div className="transcript-empty">
        <p>{job ? job.text : 'There is no transcript for this yet.'}{job?.pct != null ? ` ${job.pct}%` : ''}</p>
        {job ? <button className="btn" onClick={() => stop(itemId)}>Stop</button> : (
          <div className="row">
            {canCaption && <button className="btn primary" onClick={() => make(itemId, 'captions')}>Get captions</button>}
            <button className="btn" onClick={() => make(itemId, 'speech')}>Transcribe audio</button>
          </div>
        )}
        <p className="hint">{canCaption ? 'Captions are quick. Transcribing the audio listens to the video on this computer and takes a few minutes.' : 'This listens to the recording on this computer and takes a few minutes.'}</p>
      </div>
    )
  }
  return (
    <div className="transcript">
      <div className="row">
        <input className="input" type="search" placeholder="Search this transcript" aria-label="Search this transcript" value={q} onChange={(e) => setQ(e.target.value)} />
      </div>
      <p className="hint">{SOURCE_LABEL[t.source]} · {t.segments.length} lines · <button className="link" onClick={() => ipc.transcriptDelete(itemId)}>Delete</button></p>
      <ol className="tlines">
        {lines.map((s, i) => (
          <li key={i}>
            <button className="tline" disabled={!onJump} onClick={() => onJump?.(s.start)}><span className="tstamp">{formatClock(s.start)}</span> {s.text}</button>
          </li>
        ))}
        {lines.length === 0 && <li className="hint">Nothing matches.</li>}
      </ol>
    </div>
  )
}
