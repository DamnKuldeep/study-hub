import { ItemMenu } from '../library/ItemMenu'
import { TagBar } from '../tags/TagBar'
import { useCallback, useEffect, useState } from 'react'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ipc } from '../../core/ipc'
import { formatClock, formatLength } from '../../core/format'
import { attempt, toast } from '../../core/ui/toast'
import { Thumb } from '../../core/ui/Thumb'
import type { Item, VideoChoice } from '../../core/types'
import { Menu } from '../../core/ui/Menu'
import { PlayIcon, TrashIcon } from '../../core/ui/icons'
import { VideoPicker, type PickerVideo } from './VideoPicker'
import { NotesPanel } from '../notes/NotesPanel'
import { useLibrary } from '../library/store'
import './video.css'

export function PlaylistView({ item }: { item: Item }) {
  const open = useLibrary((s) => s.open)
  const go = useLibrary((s) => s.go)
  const fetchThumbnails = useLibrary((s) => s.fetchThumbnails)
  const thumbsVersion = useLibrary((s) => s.thumbsVersion)
  const [videos, setVideos] = useState<Item[]>([])
  const [syncing, setSyncing] = useState(false)
  const [picking, setPicking] = useState<{ all: boolean; videos: PickerVideo[] } | null>(null)

  const load = useCallback(async () => {
    const v = await attempt(() => ipc.playlistVideos(item.id))
    if (v) setVideos(v)
  }, [item.id])
  useEffect(() => { load() }, [load, thumbsVersion])
  useEffect(() => { fetchThumbnails() }, [fetchThumbnails, item.id])

  const done = videos.filter((v) => v.status === 'done').length
  const total = videos.reduce((n, v) => n + v.duration, 0)
  const left = videos.filter((v) => v.status !== 'done').reduce((n, v) => n + Math.max(0, v.duration - v.progress), 0)
  const resume = videos.find((v) => v.status !== 'done')
  const pct = videos.length ? Math.round((done / videos.length) * 100) : 0

  /** Ask YouTube what is in the playlist now. `all` also lists videos left out earlier. */
  const check = async (all: boolean) => {
    setSyncing(true)
    const found = await attempt(() => ipc.playlistCandidates(item.id))
    setSyncing(false)
    if (!found) return
    const list: PickerVideo[] = [
      ...found.fresh.map((v) => ({ ...v, tag: 'New', checked: true })),
      ...(all ? found.skipped.map((v) => ({ ...v, tag: 'Left out', checked: false })) : []),
    ]
    if (list.length === 0) {
      const n = found.skipped.length
      toast.info(n ? `Nothing new. ${n} ${n === 1 ? 'video is' : 'videos are'} left out. Use "Choose videos" in the ⋯ menu to add them.` : 'Already up to date')
      return
    }
    setPicking({ all, videos: list })
  }

  const confirm = async (chosen: VideoChoice[], left: VideoChoice[]) => {
    setPicking(null)
    // Only videos that were new are remembered as left out; ones already left out stay that way.
    const added = await attempt(() => ipc.playlistAdd(item.id, chosen, left.map((v) => v.external_id)))
    if (added === undefined) return
    toast.info(added ? `Added ${added} ${added === 1 ? 'video' : 'videos'}` : 'Nothing added')
    load()
    fetchThumbnails()
  }

  const remove = async (v: Item) => {
    if (await attempt(async () => { await ipc.removePlaylistVideo(v.id); return true })) {
      toast.info(`Removed "${v.title}". It is in the Trash for 30 days, and "Choose videos" can bring it back.`)
      load()
    }
  }

  return (
    <section className="view wide">
      <header className="view-head">
        <div>
          <button className="link" onClick={() => (item.folder_id ? go({ kind: 'folder', id: item.folder_id }) : go({ kind: 'unsorted' }))}>‹ Back</button>
          <h1>{item.title}</h1>
          <p className="hint">{done} of {videos.length} done · {formatLength(left)} left of {formatLength(total)}</p>
          <TagBar itemId={item.id} />
        </div>
        <div className="head-actions">
          {item.source && <button className="btn" onClick={() => openUrl(item.source!)}>Open on YouTube</button>}
          <button className="btn" disabled={syncing} onClick={() => check(false)}>{syncing ? 'Checking…' : 'Check for new videos'}</button>
          {resume && <button className="btn primary" onClick={() => open(resume.id)}>{resume.progress > 0 ? 'Continue' : 'Start'}</button>}
          <ItemMenu item={item} extra={[{ label: 'Choose videos…', icon: <PlayIcon />, onClick: () => check(true) }]} />
        </div>
      </header>
      <div className="bar" aria-label={`${pct}% done`}><span style={{ width: `${pct}%` }} /></div>

      <div className="watch-grid">
        <div className="list">
          {videos.map((v, i) => (
            <div key={v.id} className="item-row folder-row">
              <button className="folder-open" onClick={() => open(v.id)}>
              <Thumb hash={v.thumb_hash} fallback={<span className="kind-badge">{i + 1}</span>}>
                <span className="thumb-num">{i + 1}</span>
                {v.status !== 'done' && v.duration > 0 && v.progress > 0 && (
                  <span className="thumb-progress"><span style={{ width: `${Math.min(100, (v.progress / v.duration) * 100)}%` }} /></span>
                )}
              </Thumb>
              <div className="item-main">
                <div className="item-title">{v.title}</div>
                <div className="hint">
                  {v.duration ? formatClock(v.duration) : ''}{v.progress > 0 && v.status !== 'done' ? ` · stopped at ${formatClock(v.progress)}` : ''}
                </div>
              </div>
              <span className={`chip ${v.status}`}>{v.status === 'done' ? 'Done' : v.status === 'reading' ? 'Watching' : 'New'}</span>
              </button>
              <Menu label={`Actions for ${v.title}`} items={[{ label: 'Remove from this playlist', icon: <TrashIcon size={16} />, danger: true, onClick: () => remove(v) }]} />
            </div>
          ))}
        </div>
        <div className="stack"><h2>Notes</h2><NotesPanel itemId={item.id} /></div>
      </div>
      {picking && (
        <VideoPicker
          title={picking.all ? 'Choose videos' : 'New videos in this playlist'}
          intro={picking.all ? 'Tick the videos you want in this playlist. Videos you leave out stay out when you check for new ones.' : 'These were added to the playlist on YouTube. Untick any you don\'t want; they won\'t be offered again.'}
          videos={picking.videos}
          confirmLabel={(n) => (n ? `Add ${n} ${n === 1 ? 'video' : 'videos'}` : 'Done')}
          onConfirm={confirm}
          onClose={() => setPicking(null)}
        />
      )}
    </section>
  )
}
