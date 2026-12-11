import { useEffect, useRef, useState } from 'react'
import { ipc } from '../../core/ipc'
import { attempt } from '../../core/ui/toast'
import { vaultUrl } from '../../core/vault'
import type { Focus, Item } from '../../core/types'
import { NotesPanel } from '../notes/NotesPanel'
import { TranscriptPanel } from '../video/TranscriptPanel'
import { FileFrame } from './FileFrame'

const AUDIO = new Set(['mp3', 'wav', 'm4a', 'ogg', 'flac', 'aac', 'opus'])
const SAVE_EVERY_MS = 5000

/** An audio or video file from your computer: remembers where you stopped, and notes can pin to a moment. */
export function MediaView({ item, focus }: { item: Item; focus?: Focus }) {
  const el = useRef<HTMLMediaElement | null>(null)
  const [failed, setFailed] = useState(false)
  const ext = item.ext ?? ''
  const isAudio = AUDIO.has(ext)

  const remember = () => {
    const m = el.current
    if (!m || !Number.isFinite(m.duration) || m.currentTime < 1) return
    attempt(() => ipc.saveProgress(item.id, Math.floor(m.currentTime), Math.floor(m.duration)))
  }

  useEffect(() => {
    const timer = setInterval(() => { if (el.current && !el.current.paused) remember() }, SAVE_EVERY_MS)
    return () => { clearInterval(timer); remember() }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [item.id])

  // Pick up where you left off, or at the moment a search result pointed to.
  const onLoaded = () => {
    const m = el.current
    if (!m) return
    const near = Number.isFinite(m.duration) && item.progress >= m.duration - 5
    const start = focus?.second ?? (near ? 0 : item.progress)
    if (start > 0) m.currentTime = start
  }

  const src = item.blob_hash ? vaultUrl(item.blob_hash, ext) : ''
  const player = failed ? (
    <div className="card media-fail">
      <p>This player can't open this kind of file (some formats, like .mkv and .avi, aren't supported inside the app).</p>
      <button className="btn primary" onClick={() => attempt(() => ipc.openExternally(item.id))}>Open in default app</button>
    </div>
  ) : (
    <div className="media-body">
      {isAudio
        ? <audio ref={(n) => { el.current = n }} src={src} controls preload="metadata" onLoadedMetadata={onLoaded} onError={() => setFailed(true)} onPause={remember} />
        : <video ref={(n) => { el.current = n }} src={src} controls preload="metadata" onLoadedMetadata={onLoaded} onError={() => setFailed(true)} onPause={remember} />}
    </div>
  )

  return (
    <FileFrame
      item={item}
      notes={
        <NotesPanel
          itemId={item.id}
          currentSecond={() => el.current?.currentTime ?? 0}
          onJump={(s) => { if (el.current) { el.current.currentTime = s; el.current.play().catch(() => {}) } }}
        />
      }
    >
      {player}
      <details className="media-transcript">
        <summary>Transcript</summary>
        <TranscriptPanel itemId={item.id} canCaption={false} onJump={(s) => { if (el.current) { el.current.currentTime = s; el.current.play().catch(() => {}) } }} />
      </details>
    </FileFrame>
  )
}
