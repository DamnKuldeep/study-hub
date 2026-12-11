import { useState } from 'react'
import { formatDate } from '../../core/format'
import { Dialog } from '../../core/ui/Dialog'
import { useLibrary } from './store'
import { EmptyState } from '../../core/ui/EmptyState'

export function TrashView() {
  const { trash, restore, emptyTrash } = useLibrary()
  const [confirm, setConfirm] = useState(false)
  return (
    <section className="view">
      <header className="view-head">
        <h1>Trash</h1>
        <button className="btn danger" disabled={!trash.length} onClick={() => setConfirm(true)}>Empty trash</button>
      </header>
      <p className="hint">Things you delete stay here for 30 days, then are removed for good.</p>
      {trash.length === 0 ? (
        <EmptyState doodle="bin" title="The trash is empty">Things you delete wait here for 30 days in case you change your mind.</EmptyState>
      ) : (
        <div className="list">
          {trash.map((t) => (
            <div key={t.id} className="item-row">
              <span className="kind-badge">{t.kind === 'folder' ? 'Folder' : 'File'}</span>
              <div className="item-main">
                <div className="item-title">{t.name}</div>
                <div className="hint">Deleted {formatDate(t.trashed_at)}</div>
              </div>
              <button className="btn" onClick={() => restore(t.id)}>Restore</button>
            </div>
          ))}
        </div>
      )}
      {confirm && (
        <Dialog title="Empty the trash?" onClose={() => setConfirm(false)}>
          <p style={{ margin: 0 }}>This permanently deletes everything in the trash, including the stored files. It can't be undone.</p>
          <div className="actions">
            <button className="btn" onClick={() => setConfirm(false)}>Cancel</button>
            <button className="btn danger" onClick={() => { setConfirm(false); emptyTrash() }}>Delete forever</button>
          </div>
        </Dialog>
      )}
    </section>
  )
}
