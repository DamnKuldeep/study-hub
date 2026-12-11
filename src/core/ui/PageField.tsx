interface Props {
  value: string
  onChange: (text: string) => void
  /** Fills in the page being read. */
  now?: () => string
}

/** A small page-number box. Empty means "not tied to a page". */
export function PageField({ value, onChange, now }: Props) {
  const invalid = value.trim() !== '' && !/^\d{1,6}$/.test(value.trim())
  return (
    <div className="time-field">
      <input
        className="input time-input" aria-label="Page" placeholder="Page" inputMode="numeric" value={value}
        aria-invalid={invalid} onChange={(e) => onChange(e.target.value)}
      />
      {now && <button type="button" className="btn" onClick={() => onChange(now())}>This page</button>}
      {value && <button type="button" className="btn ghost" onClick={() => onChange('')}>No page</button>}
      {invalid && <span className="hint" style={{ color: 'var(--danger)' }}>Numbers only</span>}
    </div>
  )
}
