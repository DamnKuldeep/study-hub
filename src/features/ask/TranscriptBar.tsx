import { useEffect, useState } from 'react'
import { ipc } from '../../core/ipc'
import { SOURCE_LABEL, useTranscripts } from '../../core/transcripts'
import type { MediaStatus, Scope } from '../../core/types'
import { toast } from '../../core/ui/toast'

/** Which of the chosen videos and recordings have a transcript, and a way to get the missing ones. */
export function TranscriptBar({ scope }: { scope: Scope }) {
  const [media, setMedia] = useState<MediaStatus[]>([])
  const [open, setOpen] = useState(false)
  const { jobs, version, make, stop } = useTranscripts()
  const key = JSON.stringify(scope)
  useEffect(() => { ipc.transcriptMedia(scope).then(setMedia).catch(() => setMedia([])) }, [key, version]) // eslint-disable-line react-hooks/exhaustive-deps

  if (media.length === 0) return null
  const missing = media.filter((m) => !m.source)
  const youtube = missing.filter((m) => m.kind === 'video')
  const busy = Object.keys(jobs).length > 0
  const getAll = async () => {
    let found = 0
    for (const m of youtube) if (await make(m.item_id, 'captions', true)) found++
    toast.info(`Found captions for ${found} of ${youtube.length} videos.`)
  }

  return (
    <div className="tbar">
      <p className="hint tbar-line">
        {missing.length === 0 ? `All ${media.length} ${media.length === 1 ? 'transcript is' : 'transcripts are'} ready` : `${media.length - missing.length} of ${media.length} transcripts ready`}
        {' · '}
        <button className="link" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? 'Hide' : 'Manage'}</button>
        {youtube.length > 0 && <>{' · '}<button className="link" disabled={busy} onClick={getAll}>Get all captions</button></>}
      </p>
      {open && (
        <ul className="tlist">
          {media.map((m) => {
            const job = jobs[m.item_id]
            return (
              <li key={m.item_id}>
                <span className="trunc" title={m.title}>{m.title}</span>
                {job ? (
                  <span className="tstate">
                    <span className="hint">{job.text}{job.pct != null ? ` ${job.pct}%` : ''}</span>
                    <button className="link" onClick={() => stop(m.item_id)}>Stop</button>
                  </span>
                ) : m.source ? (
                  <span className="tstate">
                    <span className="hint">{SOURCE_LABEL[m.source]}</span>
                    <button className="link" onClick={async () => { await ipc.transcriptDelete(m.item_id) }}>Delete</button>
                  </span>
                ) : (
                  <span className="tstate">
                    {m.kind === 'video' && <button className="link" disabled={busy} onClick={() => make(m.item_id, 'captions')}>Get captions</button>}
                    <button className="link" disabled={busy} onClick={() => make(m.item_id, 'speech')}>Transcribe audio</button>
                  </span>
                )}
              </li>
            )
          })}
        </ul>
      )}
    </div>
  )
}
