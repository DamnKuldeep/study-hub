import { useState } from 'react'
import { Dialog } from '../../core/ui/Dialog'
import { useLibrary } from '../library/store'
import { pathTo } from '../library/tree'
import { SYNTAX_CALLOUT, SYNTAX_TIPS } from './commands'
import { useNewPage } from './newPage'

export function NewPageDialog() {
  const { open, folder, close } = useNewPage()
  if (!open) return null
  return <Form key={folder ?? 'none'} folder={folder} onClose={close} />
}

const TIPS_KEY = 'studyhub.page.syntaxTip'

function Form({ folder, onClose }: { folder: string | null; onClose: () => void }) {
  const folders = useLibrary((s) => s.folders)
  const createPage = useLibrary((s) => s.createPage)
  const [title, setTitle] = useState('')
  const [tip, setTip] = useState(() => { try { return localStorage.getItem(TIPS_KEY) !== 'off' } catch { return true } })
  const where = folder ? pathTo(folders, folder).map((f) => f.name).join(' › ') : 'Unsorted'

  const toggleTip = (on: boolean) => {
    setTip(on)
    try { localStorage.setItem(TIPS_KEY, on ? 'on' : 'off') } catch { /* remembering is optional */ }
  }
  const submit = async () => {
    onClose()
    await createPage(folder, title.trim() || 'Untitled', tip ? SYNTAX_CALLOUT : '')
  }

  return (
    <Dialog title="New page" onClose={onClose}>
      <form onSubmit={(e) => { e.preventDefault(); void submit() }} style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div>
          <label className="label" htmlFor="page-title">Title</label>
          <input id="page-title" className="input" autoFocus placeholder="Untitled" value={title} onChange={(e) => setTitle(e.target.value)} />
          <p className="hint" style={{ margin: '6px 0 0' }}>Saved in <strong>{where}</strong>. You can rename it any time.</p>
        </div>
        <label className="check-row">
          <input type="checkbox" checked={tip} onChange={(e) => toggleTip(e.target.checked)} />
          <span>Put a one-line syntax reminder at the top of the page</span>
        </label>
        <details className="tips">
          <summary>Syntax you can type</summary>
          <ul className="syntax-list">{SYNTAX_TIPS.map((t) => <li key={t.keys}><kbd>{t.keys}</kbd><span>{t.does}</span></li>)}</ul>
        </details>
        <div className="actions">
          <button type="button" className="btn" onClick={onClose}>Cancel</button>
          <button type="submit" className="btn primary">Create page</button>
        </div>
      </form>
    </Dialog>
  )
}
