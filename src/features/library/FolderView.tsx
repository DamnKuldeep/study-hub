import { useCallback, useState } from 'react'
import { open } from '@tauri-apps/plugin-dialog'
import { Menu } from '../../core/ui/Menu'
import { PromptDialog } from '../../core/ui/PromptDialog'
import { DEFAULT_FOLDER_COLOR } from './colors'
import { FolderMenu } from './FolderMenu'
import { ItemRow } from './ItemRow'
import { FolderPlusIcon, PageIcon, PlayIcon, PlusIcon, Search, Upload } from '../../core/ui/icons'
import { useSearch } from '../search/store'
import { useLibrary } from './store'
import { pathTo } from './tree'
import { useFileDrop } from './useFileDrop'
import { EmptyState } from '../../core/ui/EmptyState'
import { Doodle } from '../../core/ui/Doodles'
import { ViewToggle } from '../../core/ui/ViewToggle'
import { SortMenu } from '../../core/ui/SortMenu'
import { sortItems } from '../../core/sort'
import { useLayout } from '../../core/layout'
import { VideoPicker } from '../video/VideoPicker'
import { ipc } from '../../core/ipc'
import { attempt, toast } from '../../core/ui/toast'
import type { YoutubePreview } from '../../core/types'
import { useNewPage } from '../pages/newPage'

type Modal = 'youtube' | 'sub' | null

/** One folder (id) or the unsorted pile (id = null). */
export function FolderView({ id }: { id: string | null }) {
  const { folders, items, go, createFolder, importPaths, importYoutube } = useLibrary()
  const [modal, setModal] = useState<Modal>(null)
  const [choosing, setChoosing] = useState<{ url: string; preview: YoutubePreview } | null>(null)
  const listClass = useLayout((s) => (s.listView === 'grid' ? 'list grid' : 'list'))
  const sort = useLayout((s) => s.sort)
  const showSearch = useSearch((s) => s.show)
  const folder = folders.find((f) => f.id === id)
  const subfolders = id ? folders.filter((f) => f.parent_id === id) : []

  const addPaths = useCallback((paths: string[]) => importPaths(id, paths), [id, importPaths])
  useFileDrop(addPaths)

  const pick = async () => {
    const chosen = await open({ multiple: true })
    if (chosen) addPaths(Array.isArray(chosen) ? chosen : [chosen])
  }

  const close = () => setModal(null)

  /** A single video is added straight away; for a playlist you choose which videos to add first. */
  const addYoutube = async (url: string) => {
    toast.info('Fetching from YouTube…')
    const preview = await attempt(() => ipc.previewYoutube(url))
    if (!preview) return
    if (preview.kind === 'playlist' && preview.videos.length > 1) setChoosing({ url, preview })
    else await importYoutube(id, url)
  }
  const crumbs = id ? pathTo(folders, id).slice(0, -1) : []

  return (
    <section className="view">
      <header className="view-head">
        <div>
          {crumbs.length > 0 && (
            <div className="hint">
              {crumbs.map((c) => (
                <button key={c.id} className="link" onClick={() => go({ kind: 'folder', id: c.id })}>{c.name} ›</button>
              ))}
            </div>
          )}
          <h1>
            {folder && <span className="dot" style={{ background: folder.color ?? DEFAULT_FOLDER_COLOR }} />}
            {folder?.name ?? 'Unsorted'}
          </h1>
        </div>
        <span className="view-doodle" aria-hidden="true"><Doodle name="folder" size={72} /></span>
        <div className="head-actions">
          <SortMenu />
          <ViewToggle />
          <button className="btn icon" aria-label="Search in this folder" title="Search in this folder" onClick={() => showSearch(id ?? 'unsorted')}><Search /></button>
          <Menu
            text="New" primary icon={<PlusIcon />} label="Add to this folder"
            items={[
              { label: 'Page (Markdown)', icon: <PageIcon />, onClick: () => useNewPage.getState().show(id) },
              { label: 'Files from your computer…', icon: <Upload size={16} />, onClick: pick },
              { label: 'YouTube video or playlist…', icon: <PlayIcon />, onClick: () => setModal('youtube') },
              ...(id ? [{ label: 'Subfolder', icon: <FolderPlusIcon />, onClick: () => setModal('sub') }] : []),
            ]}
          />
          {folder && <FolderMenu folder={folder} />}
        </div>
      </header>

      {subfolders.length > 0 && (
        <div className="list">
          {subfolders.map((f) => (
            <div key={f.id} className="item-row folder-row">
              <button className="folder-open" onClick={() => go({ kind: 'folder', id: f.id })}>
                <span className="dot" style={{ background: f.color ?? DEFAULT_FOLDER_COLOR }} />
                <div className="item-main"><div className="item-title">{f.name}</div></div>
                <span className="hint">{f.item_count} {f.item_count === 1 ? 'item' : 'items'}</span>
              </button>
              <FolderMenu folder={f} withCreate />
            </div>
          ))}
        </div>
      )}

      {items.length === 0 && subfolders.length === 0 ? (
        <EmptyState doodle="upload" title="This folder is empty" action={<><button className="btn primary" onClick={pick}>Add files</button><button className="btn" onClick={() => useNewPage.getState().show(id)}>Write a page</button></>}>Drag files in from your computer, or add them here. They are copied into your library, so the originals can be deleted afterwards. Or write your own notes as a page.</EmptyState>
      ) : (
        <div className={listClass}>{sortItems(items, sort).map((i) => <ItemRow key={i.id} item={i} />)}</div>
      )}

      {modal === 'youtube' && (
        <PromptDialog title="Add from YouTube" label="Video or playlist link" submitLabel="Add"
          onSubmit={(u) => { close(); void addYoutube(u) }} onClose={close} />
      )}
      {modal === 'sub' && id && (
        <PromptDialog title="New subfolder" label="Name" submitLabel="Create"
          onSubmit={(n) => { createFolder(id, n); close() }} onClose={close} />
      )}
      {choosing && (
        <VideoPicker
          title="Add videos from this playlist"
          intro={`"${choosing.preview.title}" has ${choosing.preview.videos.length} videos. Untick the ones you don't want. You can add them later from the playlist.`}
          videos={choosing.preview.videos.map((v) => ({ ...v, checked: true }))}
          confirmLabel={(n) => `Add ${n} ${n === 1 ? 'video' : 'videos'}`}
          onConfirm={(chosen, left) => { const c = choosing; setChoosing(null); toast.info('Adding from YouTube…'); void importYoutube(id, c.url, left.length ? chosen.map((v) => v.external_id) : undefined) }}
          onClose={() => setChoosing(null)}
        />
      )}
    </section>
  )
}
