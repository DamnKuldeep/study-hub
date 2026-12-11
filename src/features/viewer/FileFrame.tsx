import { useState, type ReactNode } from 'react'
import { formatBytes, KIND_LABEL } from '../../core/format'
import { ipc } from '../../core/ipc'
import { useLayout } from '../../core/layout'
import { ChevronRight, DownloadIcon } from '../../core/ui/icons'
import type { MenuItem } from '../../core/ui/Menu'
import { ItemMenu } from '../library/ItemMenu'
import { EditableTitle } from '../../core/ui/EditableTitle'
import { IconButton } from '../../core/ui/IconButton'
import { SideRail } from '../../core/ui/SideRail'
import { StatusPicker } from '../../core/ui/StatusPicker'
import { attempt, toast } from '../../core/ui/toast'
import { pickSavePath } from '../../core/saveFile'
import type { Item, ItemStatus } from '../../core/types'
import { CanvasSection } from '../canvas/CanvasSection'
import { useLibrary } from '../library/store'
import { NotesPanel } from '../notes/NotesPanel'
import { TagBar } from '../tags/TagBar'
import './viewer.css'

interface Props {
  item: Item
  children: ReactNode
  /** Replaces the plain notes list, e.g. notes pinned to a moment in a recording. */
  notes?: ReactNode
  /** Extra buttons in the header, before the status. */
  actions?: ReactNode
  /** Pages are made here, so "open in the default app" makes no sense for them. */
  page?: boolean
  /** Extra entries for the "⋯" menu, above Move and Delete. */
  menuItems?: MenuItem[]
}

/** The shared page around every file that isn't a PDF or a YouTube video: title, the file, notes (which can fold away) and canvases. */
export function FileFrame({ item, children, notes, actions, page, menuItems = [] }: Props) {
  const go = useLibrary((s) => s.go)
  const back = () => go(item.folder_id ? { kind: 'folder', id: item.folder_id } : { kind: 'unsorted' })
  const { notesOpen, toggleNotes } = useLayout()
  const [title, setTitle] = useState(item.title)
  const [status, setStatus] = useState<ItemStatus>(item.status)

  const rename = async (t: string) => {
    const saved = await attempt(() => ipc.renameItem(item.id, t))
    if (saved) setTitle(saved.title)
    return !!saved
  }
  const saveCopy = async () => {
    const ext = item.ext ?? 'bin'
    const path = await pickSavePath(title, { name: `${ext.toUpperCase()} file`, ext })
    if (path && (await attempt(async () => { await ipc.exportItem(item.id, path); return true }))) toast.info(`Saved to ${path}`)
  }
  const changeStatus = async (next: ItemStatus) => {
    const saved = await attempt(() => ipc.setItemStatus(item.id, next))
    if (saved) setStatus(saved.status as ItemStatus)
  }

  return (
    <section className="view wide">
      <header className="view-head">
        <div>
          <button className="link" onClick={back}>‹ Back</button>
          <EditableTitle className="watch-title" value={title} onSave={rename} />
          <p className="hint">{page ? 'Page' : KIND_LABEL[item.kind] ?? 'File'} · {formatBytes(item.size)}</p>
          <TagBar itemId={item.id} />
        </div>
        <div className="head-actions">
          {actions}
          <StatusPicker value={status} onChange={changeStatus} />
          {!page && <button className="btn" onClick={() => attempt(() => ipc.openExternally(item.id))}>Open in default app</button>}
          <ItemMenu item={item} extra={[
            ...menuItems,
            ...(!page && item.blob_hash ? [{ label: 'Save a copy…', icon: <DownloadIcon />, onClick: saveCopy }] : []),
          ]} />
        </div>
      </header>
      <div className="stack">
        <div className={`file-layout${page ? ' solo' : notesOpen ? '' : ' collapsed'}`}>
          <div className="file-body">{children}</div>
          {page ? null : notesOpen ? (
            <aside className="file-side">
              <div className="side-head">
                <h2>Notes</h2>
                <IconButton label="Hide notes" onClick={toggleNotes}><ChevronRight /></IconButton>
              </div>
              {notes ?? <NotesPanel itemId={item.id} />}
            </aside>
          ) : (
            <SideRail label="Notes" onOpen={toggleNotes} />
          )}
        </div>
        <CanvasSection itemId={item.id} />
      </div>
    </section>
  )
}
