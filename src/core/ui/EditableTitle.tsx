import { useState } from 'react'
import { Pencil } from './icons'

/** A heading that can be renamed in place: click the pencil, type, press Enter. */
export function EditableTitle({ value, onSave, className }: { value: string; onSave: (title: string) => Promise<boolean>; className?: string }) {
  const [editing, setEditing] = useState(false)
  const [text, setText] = useState(value)

  const finish = async (save: boolean) => {
    setEditing(false)
    const next = text.trim()
    if (save && next && next !== value) await onSave(next)
  }

  if (editing) {
    return (
      <input
        className={`input title-input ${className ?? ''}`} aria-label="Title" autoFocus value={text} maxLength={200}
        onChange={(e) => setText(e.target.value)} onFocus={(e) => e.target.select()}
        onBlur={() => finish(true)}
        onKeyDown={(e) => { if (e.key === 'Enter') finish(true); else if (e.key === 'Escape') finish(false) }}
      />
    )
  }
  return (
    <h1 className={`editable-title ${className ?? ''}`}>
      <span>{value}</span>
      <button className="icon-link" title="Rename" aria-label="Rename" onClick={() => { setText(value); setEditing(true) }}><Pencil /></button>
    </h1>
  )
}
