import { useState } from 'react'
import { useLayout } from '../../core/layout'
import { ClockIcon, GearIcon, InboxIcon, Search, TrashIcon } from '../../core/ui/icons'
import { Logo } from '../../core/ui/Logo'
import { Doodle } from '../../core/ui/Doodles'
import { FolderMenu } from './FolderMenu'
import { PromptDialog } from '../../core/ui/PromptDialog'
import { DEFAULT_FOLDER_COLOR } from './colors'
import { useSearch } from '../search/store'
import { useLibrary, type View } from './store'
import { buildTree, flatten } from './tree'

export function Sidebar() {
  const { folders, view, expanded, go, toggle, createFolder, tags } = useLibrary()
  const showSearch = useSearch((s) => s.show)
  const toggleSidebar = useLayout((s) => s.toggleSidebar)
  const [creating, setCreating] = useState(false)

  const tree = buildTree(folders)
  const hasKids = new Set(folders.map((f) => f.parent_id))
  const rows = flatten(tree, expanded)
  const active = (v: View) => (v.kind === view.kind && (v.kind !== 'folder' || (view.kind === 'folder' && view.id === v.id)) ? ' active' : '')

  return (
    <nav className="sidebar">
      <div className="brand">
        <span className="brand-name"><Logo size={28} />Study Hub</span>
        <button className="btn ghost icon" aria-label="Hide sidebar" title="Hide sidebar (Ctrl+B)" onClick={toggleSidebar}>«</button>
      </div>
      <button className="search-trigger" onClick={() => showSearch()} title="Search everything (Ctrl+K)">
        <Search /><span>Search everything</span><kbd>Ctrl K</kbd>
      </button>
      <button className={`nav-row${active({ kind: 'recent' })}`} onClick={() => go({ kind: 'recent' })}><ClockIcon /><span>Recent</span></button>
      <button className={`nav-row${active({ kind: 'unsorted' })}`} onClick={() => go({ kind: 'unsorted' })} title="Files that are not in any folder yet"><InboxIcon /><span>Unsorted</span></button>

      <div className="nav-label">
        <span>Folders</span>
        <button className="btn ghost icon" aria-label="New folder" title="New folder" onClick={() => setCreating(true)}>+</button>
      </div>
      <div className="tree">
        {rows.map(({ node, depth }) => (
          <div key={node.id} className={`nav-row${active({ kind: 'folder', id: node.id })}`} style={{ paddingLeft: 8 + depth * 16 }}>
            <button className="chev" aria-label={expanded[node.id] ? 'Collapse' : 'Expand'}
              style={{ visibility: hasKids.has(node.id) ? 'visible' : 'hidden' }} onClick={() => toggle(node.id)}>
              {expanded[node.id] ? '▾' : '▸'}
            </button>
            <button className="nav-name" onClick={() => go({ kind: 'folder', id: node.id })}>
              <span className="dot" style={{ background: node.color ?? DEFAULT_FOLDER_COLOR }} />
              <span className="trunc">{node.name}</span>
              <span className="hint">{node.item_count || ''}</span>
            </button>
            <FolderMenu folder={node} withCreate />
          </div>
        ))}
        {rows.length === 0 && <p className="hint" style={{ padding: '0 12px' }}>No folders yet. Press + to make one.</p>}
      </div>

      {tags.length > 0 && (
        <div className="tags-nav">
          <div className="nav-label"><span>Tags</span></div>
          {tags.map((t) => (
            <button key={t.name} className={`nav-row nav-tag${active({ kind: 'tag', name: t.name })}`} onClick={() => go({ kind: 'tag', name: t.name })}>
              <span className="trunc">#{t.name}</span><span className="hint">{t.count}</span>
            </button>
          ))}
        </div>
      )}

      <div className="sidebar-doodle" aria-hidden="true"><Doodle name="spark" size={54} /><Doodle name="pencil" size={54} /></div>
      <div className="sidebar-foot">
        <button className={`nav-row${active({ kind: 'trash' })}`} onClick={() => go({ kind: 'trash' })}><TrashIcon /><span>Trash</span></button>
        <button className={`nav-row${active({ kind: 'settings' })}`} onClick={() => go({ kind: 'settings' })}><GearIcon /><span>Settings</span></button>
      </div>

      {creating && (
        <PromptDialog title="New folder" label="Name" submitLabel="Create"
          onSubmit={(n) => { createFolder(null, n); setCreating(false) }} onClose={() => setCreating(false)} />
      )}
    </nav>
  )
}
