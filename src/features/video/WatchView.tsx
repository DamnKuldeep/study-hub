import { ItemMenu } from '../library/ItemMenu'
import { useLayout } from '../../core/layout'
import { useCallback, useEffect, useRef, useState } from 'react'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ipc } from '../../core/ipc'
import { formatClock } from '../../core/format'
import { attempt } from '../../core/ui/toast'
import type { Item } from '../../core/types'
import { ChevronRight } from '../../core/ui/icons'
import { EditableTitle } from '../../core/ui/EditableTitle'
import { TagBar } from '../tags/TagBar'
import { IconButton } from '../../core/ui/IconButton'
import { SideRail } from '../../core/ui/SideRail'
import { Tabs } from '../../core/ui/Tabs'
import { CanvasSection } from '../canvas/CanvasSection'
import { NotesPanel } from '../notes/NotesPanel'
import { TranscriptPanel } from './TranscriptPanel'
import { UpNext } from './UpNext'
import { useLibrary } from '../library/store'
import { createPlayer, STATE, type YTPlayer } from './youtube'
import { ZoomFrame } from './ZoomFrame'
import './video.css'

const SAVE_EVERY_MS = 5000

export function WatchView({ item }: { item: Item }) {
  const open = useLibrary((s) => s.open)
  const go = useLibrary((s) => s.go)
  const { notesOpen, toggleNotes } = useLayout()
  const fetchThumbnails = useLibrary((s) => s.fetchThumbnails)
  const thumbsVersion = useLibrary((s) => s.thumbsVersion)
  const host = useRef<HTMLDivElement>(null)
  const player = useRef<YTPlayer | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [tab, setTab] = useState<'notes' | 'transcript' | 'queue'>('notes')
  const [title, setTitle] = useState(item.title)
  const [siblings, setSiblings] = useState<Item[]>([])

  useEffect(() => {
    if (item.parent_id) ipc.playlistVideos(item.parent_id).then(setSiblings).catch(() => setSiblings([]))
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [item.parent_id, thumbsVersion])
  useEffect(() => { fetchThumbnails() }, [fetchThumbnails, item.id])

  const index = siblings.findIndex((v) => v.id === item.id)
  const next = index >= 0 ? siblings[index + 1] : undefined
  const nextId = useRef<string | undefined>(undefined)
  nextId.current = next?.id
  const prev = index > 0 ? siblings[index - 1] : undefined

  const save = useCallback(() => {
    const p = player.current
    if (!p) return
    const t = Math.floor(p.getCurrentTime())
    if (t > 0) attempt(() => ipc.saveProgress(item.id, t, Math.floor(p.getDuration()) || undefined))
  }, [item.id])

  useEffect(() => {
    let cancelled = false
    let timer: ReturnType<typeof setInterval> | undefined
    const el = document.createElement('div')
    host.current?.appendChild(el)
    const nearEnd = item.duration > 0 && item.progress >= item.duration - 10
    const resumeAt = item.status === 'done' || nearEnd ? 0 : item.progress

    createPlayer(el, item.external_id ?? '', resumeAt, {
      onState: (state) => {
        clearInterval(timer)
        if (state === STATE.PLAYING) timer = setInterval(save, SAVE_EVERY_MS)
        if (state === STATE.PAUSED) save()
        if (state === STATE.ENDED) {
          const p = player.current
          if (p) attempt(() => ipc.saveProgress(item.id, Math.floor(p.getDuration()), Math.floor(p.getDuration())))
          if (nextId.current) open(nextId.current)
        }
      },
      onError: (code) => setError(`YouTube could not play this video here (error ${code}).`),
    })
      .then((p) => (cancelled ? p.destroy() : (player.current = p)))
      .catch((e) => setError(String(e.message ?? e)))

    return () => {
      cancelled = true
      clearInterval(timer)
      save()
      player.current?.destroy()
      player.current = null
    }
    // One player per video. The next video is read from a ref when this one ends.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [item.id])

  const back = () => (item.parent_id ? open(item.parent_id) : go({ kind: 'recent' }))

  return (
    <section className="view wide watch">
      <header className="view-head">
        <div>
          <button className="link" onClick={back}>‹ {item.parent_id ? 'Back to playlist' : 'Back'}</button>
          <EditableTitle className="watch-title" value={title} onSave={async (t) => { const it = await attempt(() => ipc.renameItem(item.id, t)); if (it) setTitle(it.title); return !!it }} />
          <TagBar itemId={item.id} />
        </div>
        <div className="head-actions">
          <button className="btn" disabled={!prev} onClick={() => prev && open(prev.id)}>Previous</button>
          <button className="btn" disabled={!next} onClick={() => next && open(next.id)}>Next</button>
          {!item.parent_id && <ItemMenu item={item} />}
        </div>
      </header>

      <div className="stack">
        <div className={`watch-top${notesOpen ? '' : ' collapsed'}`}>
          <div className="watch-main">
            <div className="player-wrap">
              <ZoomFrame layer={host} player={player} />
              {error && (
                <div className="card player-error">
                  <p style={{ margin: 0 }}>{error}</p>
                  <button className="btn" onClick={() => openUrl(`https://www.youtube.com/watch?v=${item.external_id}`)}>Open on YouTube</button>
                </div>
              )}
            </div>
            <p className="hint">
              {item.duration ? `Length ${formatClock(item.duration)}. ` : ''}
              Progress saves automatically. Pinch on the touchpad to zoom into any part of the video.
            </p>
          </div>
          {notesOpen ? <aside className="watch-side">
            <div className="side-head">
              <Tabs value={tab} onChange={setTab} options={[{ id: 'notes', label: 'Notes' }, { id: 'transcript', label: 'Transcript' }, ...(siblings.length > 1 ? [{ id: 'queue' as const, label: 'Up next' }] : [])]} />
              <IconButton label="Hide notes" onClick={toggleNotes}><ChevronRight /></IconButton>
            </div>
            <div className="side-body">
              {tab === 'transcript' ? (
                <TranscriptPanel itemId={item.id} canCaption onJump={(t) => { player.current?.seekTo(t, true); player.current?.playVideo() }} />
              ) : tab === 'queue' && siblings.length > 1 ? (
                <UpNext videos={siblings} currentId={item.id} onOpen={open} />
              ) : (
                <NotesPanel
                  itemId={item.id}
                  currentSecond={() => player.current?.getCurrentTime() ?? 0}
                  onJump={(t) => { player.current?.seekTo(t, true); player.current?.playVideo() }}
                />
              )}
            </div>
          </aside> : <SideRail label="Notes" onOpen={toggleNotes} />}
        </div>
        <CanvasSection itemId={item.id} />
      </div>
    </section>
  )
}
