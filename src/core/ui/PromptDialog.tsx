import { useState } from 'react'
import { Dialog } from './Dialog'

interface Props {
  title: string
  label: string
  initial?: string
  submitLabel?: string
  onSubmit: (value: string) => void
  onClose: () => void
}

export function PromptDialog({ title, label, initial = '', submitLabel = 'Save', onSubmit, onClose }: Props) {
  const [value, setValue] = useState(initial)
  return (
    <Dialog title={title} onClose={onClose}>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          onSubmit(value)
        }}
        style={{ display: 'flex', flexDirection: 'column', gap: 14 }}
      >
        <div>
          <label className="label" htmlFor="prompt-input">{label}</label>
          <input id="prompt-input" className="input" autoFocus value={value} onChange={(e) => setValue(e.target.value)} />
        </div>
        <div className="actions">
          <button type="button" className="btn" onClick={onClose}>Cancel</button>
          <button type="submit" className="btn primary" disabled={!value.trim()}>{submitLabel}</button>
        </div>
      </form>
    </Dialog>
  )
}
