import { useEffect, useState } from 'react'
import { Dialog } from '../core/ui/Dialog'

const ROWS: [string[], string][] = [
  [['Ctrl', 'K'], 'Search everything'],
  [['Ctrl', 'J'], 'Open or close the AI panel (when a file is open)'],
  [['Ctrl', 'B'], 'Show or hide the sidebar'],
  [['Ctrl', 'Shift', 'N'], 'New page in this folder'],
  [['Ctrl', 'Shift', '+'], 'Make the whole app bigger'],
  [['Ctrl', 'Shift', '−'], 'Make the whole app smaller'],
  [['Enter'], 'Send a question to the AI'],
  [['Shift', 'Enter'], 'New line in the AI box'],
  [['Esc'], 'Close the top popup'],
  [['?'], 'Show this list'],
]

/** Press ? anywhere (outside a text box) to see the keyboard shortcuts. */
export function ShortcutsDialog() {
  const [open, setOpen] = useState(false)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null
      const typing = !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable)
      if (e.key === '?' && !typing && !e.ctrlKey && !e.metaKey) { e.preventDefault(); setOpen((o) => !o) }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])
  if (!open) return null
  return (
    <Dialog title="Keyboard shortcuts" onClose={() => setOpen(false)}>
      <dl className="shortcuts">
        {ROWS.map(([keys, what]) => (
          <div key={what}><dt>{keys.map((k) => <kbd key={k}>{k}</kbd>)}</dt><dd>{what}</dd></div>
        ))}
      </dl>
      <div className="actions"><button className="btn" onClick={() => setOpen(false)}>Close</button></div>
    </Dialog>
  )
}
