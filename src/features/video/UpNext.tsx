import { formatClock } from '../../core/format'
import type { Item } from '../../core/types'
import { Thumb } from '../../core/ui/Thumb'

/** The other videos in this playlist, so you can jump around without leaving the page. */
export function UpNext({ videos, currentId, onOpen }: { videos: Item[]; currentId: string; onOpen: (id: string) => void }) {
  return (
    <div className="list">
      {videos.map((v, i) => (
        <button key={v.id} className={`item-row folder-row compact${v.id === currentId ? ' current' : ''}`} onClick={() => v.id !== currentId && onOpen(v.id)}>
          <Thumb hash={v.thumb_hash} fallback={<span className="kind-badge">{i + 1}</span>}>
            <span className="thumb-num">{i + 1}</span>
          </Thumb>
          <div className="item-main">
            <div className="item-title wrap">{v.title}</div>
            <div className="hint">{v.duration ? formatClock(v.duration) : ''}{v.status === 'done' ? ' · Done' : v.status === 'reading' ? ' · Watching' : ''}</div>
          </div>
        </button>
      ))}
    </div>
  )
}
