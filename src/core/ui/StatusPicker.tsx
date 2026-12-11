import type { ItemStatus } from '../types'

const OPTIONS: { id: ItemStatus; label: string }[] = [
  { id: 'new', label: 'To read' },
  { id: 'reading', label: 'Reading' },
  { id: 'done', label: 'Done' },
]

/** Lets the person say where they are with an item. Nothing changes it behind their back. */
export function StatusPicker({ value, onChange }: { value: ItemStatus; onChange: (s: ItemStatus) => void }) {
  return (
    <div className="seg status-picker" role="group" aria-label="Status">
      {OPTIONS.map((o) => (
        <button key={o.id} aria-pressed={value === o.id} onClick={() => value !== o.id && onChange(o.id)}>{o.label}</button>
      ))}
    </div>
  )
}
