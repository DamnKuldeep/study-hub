import { parseClock } from '../format'

interface Props {
  value: string
  onChange: (text: string) => void
  /** When given, shows a button that fills in the current video time. */
  now?: () => string
  label?: string
}

/** A small "mm:ss" box. Empty means "no time". */
export function TimeField({ value, onChange, now, label = 'Time' }: Props) {
  const invalid = value.trim() !== '' && parseClock(value) === null
  return (
    <div className="time-field">
      <input
        className="input time-input" aria-label={label} placeholder="mm:ss" value={value}
        aria-invalid={invalid} onChange={(e) => onChange(e.target.value)}
      />
      {now && <button type="button" className="btn" onClick={() => onChange(now())}>Now</button>}
      {value && <button type="button" className="btn ghost" onClick={() => onChange('')}>No time</button>}
      {invalid && <span className="hint" style={{ color: 'var(--danger)' }}>Use mm:ss, like 12:30</span>}
    </div>
  )
}
