import { useState } from 'react'
import { formatBytes, formatClock, formatDate, formatLength, kindLabel } from '../../core/format'
import { Menu } from '../../core/ui/Menu'
import { Thumb } from '../../core/ui/Thumb'
import { PromptDialog } from '../../core/ui/PromptDialog'
import type { Item, ItemStatus } from '../../core/types'
import { ipc } from '../../core/ipc'
import { toast } from '../../core/ui/toast'
import { MoveDialog } from './MoveDialog'
import { useLibrary } from './store'

function detail(item: Item, where?: string): string {
  const place = where ? `${where} · ` : ''
  if (item.kind === 'playlist') return `${place}${item.child_done} of ${item.child_count} videos done`
  if (item.kind === 'video') return `${place}${item.duration ? formatLength(item.duration) + ' · ' : ''}${item.status === 'done' ? 'watched' : item.progress ? 'in progress' : 'new'}`
  if (item.kind === 'media') return `${place}${item.duration ? formatLength(item.duration) + ' · ' : ''}${formatBytes(item.size)}`
  if (item.kind === 'pdf' && item.duration > 0 && item.progress > 0) return `${place}page ${item.progress} of ${item.duration} · ${formatBytes(item.size)}`
  return `${place}${formatBytes(item.size)} · added ${formatDate(item.created_at)}`
}

const STATUS_LABEL: Record<ItemStatus, string> = { new: 'To read', reading: 'Reading', done: 'Done' }

export function ItemRow({ item, where }: { item: Item; where?: string }) {
  const { renameItem, moveItem, trashItem, setStatus, open, go, load } = useLibrary()
  const tags = useLibrary((s) => s.itemTags[item.id])
  const [dialog, setDialog] = useState<'rename' | 'move' | null>(null)
  const selfTracked = item.kind === 'video' || item.kind === 'playlist'
  const isPage = item.kind === 'text' && (item.ext === 'md' || item.ext === 'markdown')

  return (
    <div className="item-row">
      <Thumb hash={item.thumb_hash} fallback={<span className="kind-badge" data-kind={isPage ? 'page' : item.kind}>{kindLabel(item)}</span>}>
        {item.kind === 'playlist' && <span className="thumb-tag">{item.child_count} videos</span>}
        {item.kind === 'video' && item.duration > 0 && <span className="thumb-tag">{formatClock(item.duration)}</span>}
      </Thumb>
      <div className="item-main">
        <button className="item-open" onClick={() => open(item.id)}>
          <div className="item-title">{item.title}</div>
          <div className="hint">{detail(item, where)}</div>
        </button>
        {tags && (
          <div className="tag-line">
            {tags.map((t) => <button key={t} className="tag tag-link" onClick={() => go({ kind: 'tag', name: t })}>#{t}</button>)}
          </div>
        )}
      </div>
      {!selfTracked && (
        <select className={`chip chip-select ${item.status}`} aria-label="Status" title="Change status" value={item.status} onChange={(e) => setStatus(item.id, e.target.value as ItemStatus)}>
          {(Object.keys(STATUS_LABEL) as ItemStatus[]).map((s) => <option key={s} value={s}>{STATUS_LABEL[s]}</option>)}
        </select>
      )}
      <Menu
        items={[
          { label: 'Rename', onClick: () => setDialog('rename') },
          { label: 'Move to folder…', onClick: () => setDialog('move') },
          ...(isPage ? [{ label: 'Duplicate', onClick: () => { ipc.duplicatePage(item.id).then(() => load()).catch((e) => toast.error(e)) } }] : []),
          { label: 'Move to trash', onClick: () => trashItem(item.id), danger: true },
        ]}
      />
      {dialog === 'rename' && (
        <PromptDialog
          title="Rename" label="Title" initial={item.title}
          onSubmit={(v) => { renameItem(item.id, v); setDialog(null) }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === 'move' && (
        <MoveDialog
          title="Move to…"
          onPick={(f) => { moveItem(item.id, f); setDialog(null) }}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  )
}
