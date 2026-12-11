import { useEffect } from 'react'
import { useLayout } from '../core/layout'
import { TopBar } from './TopBar'
import { ShortcutsDialog } from './ShortcutsDialog'
import { stepZoom } from '../core/zoom'
import { Toasts } from '../core/ui/Toasts'
import { FolderView } from '../features/library/FolderView'
import { RecentView } from '../features/library/RecentView'
import { Sidebar } from '../features/library/Sidebar'
import { useLibrary } from '../features/library/store'
import { SettingsView } from '../features/settings/SettingsView'
import { SearchPalette } from '../features/search/SearchPalette'
import { useSearch } from '../features/search/store'
import { indexPending } from '../features/search/indexer'
import { startCodeRunner } from '../features/ask/runner'
import { startPageRenderer } from '../features/search/pages'
import { TagView } from '../features/tags/TagView'
import { AskDock, CornerButton, toggleDock } from '../features/ask/AskDock'
import { startTranscriptEvents } from '../core/transcripts'
import '../features/ask/ask.css'
import { ItemView } from '../features/viewer/ItemView'
import { TrashView } from '../features/library/TrashView'
import { NewPageDialog } from '../features/pages/NewPageDialog'
import { useNewPage } from '../features/pages/newPage'
import '../features/library/library.css'

export function Shell() {
  const view = useLibrary((s) => s.view)
  const load = useLibrary((s) => s.load)
  const { sidebarOpen, toggleSidebar, askOpen, askWidth } = useLayout()
  const fetchThumbnails = useLibrary((s) => s.fetchThumbnails)
  const showSearch = useSearch((s) => s.show)
  useEffect(() => { startTranscriptEvents(); startPageRenderer(); startCodeRunner() }, [])
  useEffect(() => { load().then(() => { fetchThumbnails(); indexPending() }) }, [load, fetchThumbnails])
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return
      // inside a page, Ctrl+B means bold, not "hide the sidebar"
      if (e.key.toLowerCase() === 'b' && (e.target as HTMLElement | null)?.closest?.('.page-editor')) return
      if (e.key.toLowerCase() === 'n' && e.shiftKey) {
        e.preventDefault()
        const v = useLibrary.getState().view
        useNewPage.getState().show(v.kind === 'folder' ? v.id : null)
      } else if (e.key.toLowerCase() === 'k' && !e.shiftKey) {
        e.preventDefault()
        showSearch()
      } else if (e.key.toLowerCase() === 'j' && !e.shiftKey) {
        e.preventDefault()
        toggleDock()
      } else if (e.key.toLowerCase() === 'b' && !e.shiftKey) {
        e.preventDefault()
        toggleSidebar()
      } else if (e.shiftKey && ['Equal', 'Minus', 'Digit0'].includes(e.code)) {
        // Ctrl+Shift+Plus / Minus / 0: make the whole interface bigger or smaller.
        e.preventDefault()
        e.stopPropagation()
        stepZoom(e.code === 'Equal' ? 1 : e.code === 'Minus' ? -1 : 0).catch(() => {})
      }
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [toggleSidebar, showSearch])

  return (
    <div className={`shell${sidebarOpen ? '' : ' collapsed'}${askOpen && view.kind === 'item' ? ' dock' : ''}`} style={{ '--dock-w': `${askWidth}px` } as React.CSSProperties}>
      {sidebarOpen && <Sidebar />}
      <main className="main">
        <TopBar />
        {view.kind === 'recent' && <RecentView />}
        {view.kind === 'unsorted' && <FolderView key="unsorted" id={null} />}
        {view.kind === 'folder' && <FolderView key={view.id} id={view.id} />}
        {view.kind === 'trash' && <TrashView />}
        {view.kind === 'tag' && <TagView key={view.name} name={view.name} />}
        {view.kind === 'item' && <ItemView key={`${view.id}:${view.focus?.nonce ?? 0}`} id={view.id} focus={view.focus} />}
        {view.kind === 'settings' && <SettingsView />}
      </main>
      {askOpen && view.kind === 'item' && <AskDock />}
      <CornerButton />
      <SearchPalette />
      <ShortcutsDialog />
      <NewPageDialog />
      <Toasts />
    </div>
  )
}
